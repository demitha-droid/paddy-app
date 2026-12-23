use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::models::{
    AramayaNeedStatus, AramayaRiceNeed, BackupSnapshot, Commodity, LedgerEntry, LedgerKind,
    MeterReading, MillingRecord, NoticePriority, NoticeStatus, StockBalances, StoreNotice,
};
use crate::validation;
use crate::winhttp;

const EMBEDDED_CONFIG_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/firebase-config.json"));

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct SharedFirebaseConfig {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub app_id: String,
    #[serde(default)]
    pub messaging_sender_id: String,
    #[serde(default)]
    pub storage_bucket: String,
}

impl SharedFirebaseConfig {
    pub fn load() -> Option<Self> {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let side_cfg = dir.join("firebase-config.json");
                if let Ok(raw) = fs::read_to_string(side_cfg) {
                    if let Ok(cfg) = serde_json::from_str::<Self>(&raw) {
                        return Some(cfg);
                    }
                }
            }
        }
        serde_json::from_str::<Self>(EMBEDDED_CONFIG_JSON).ok()
    }

    pub fn is_configured(&self) -> bool {
        !self.project_id.trim().is_empty()
            && !self.api_key.trim().is_empty()
            && !self.project_id.trim().starts_with("YOUR_")
            && !self.api_key.trim().starts_with("YOUR_")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredAuthSession {
    uid: String,
    email: String,
    refresh_token: String,
}

#[derive(Debug, Clone)]
pub struct ActiveEditor {
    #[allow(dead_code)]
    pub uid: String,
    pub email: String,
    pub id_token: String,
    pub refresh_token: String,
}

#[derive(Debug, Clone)]
pub enum SyncEvent {
    AuthUpdated {
        is_editor: bool,
        email: Option<String>,
        unauthorized: bool,
    },
    SignInResult {
        ok: bool,
        email: Option<String>,
        error: Option<String>,
    },
    PasswordResetResult {
        ok: bool,
        error: Option<String>,
    },
    RemoteSnapshot {
        snapshot: BackupSnapshot,
        remote_initialized: bool,
    },
    RemoteNotices(Vec<StoreNotice>),
    NoticeOpResult {
        ok: bool,
        error: Option<String>,
    },
    RemoteMeterReadings(Vec<MeterReading>),
    MeterReadingOpResult {
        ok: bool,
        error: Option<String>,
    },
    RemoteAramayaNeeds(Vec<AramayaRiceNeed>),
    AramayaNeedOpResult {
        ok: bool,
        error: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedSyncPayload {
    pub snapshot: QueuedSnapshotDto,
    pub balances: QueuedBalancesDto,
    pub milled_since_service_kg: f64,
    pub editor_email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedBalancesDto {
    pub paddy_kg: f64,
    pub paddy_bags: i64,
    pub rice_kg: f64,
    pub broken_kg: f64,
    pub husk_bags: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedMillingDto {
    pub id: i64,
    pub date: Option<String>,
    pub end_date: Option<String>,
    pub variety: Option<String>,
    pub paddy_kg: Option<f64>,
    pub paddy_bags: Option<i64>,
    pub rice_kg: Option<f64>,
    pub broken_kg: Option<f64>,
    pub husk_bags: Option<i64>,
    pub meter_start: Option<f64>,
    pub meter_end: Option<f64>,
    pub service_done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedLedgerDto {
    pub id: i64,
    pub date: Option<String>,
    pub commodity: String,
    pub delta_kg: Option<f64>,
    pub delta_bags: Option<i64>,
    pub kind: String,
    pub variety: Option<String>,
    pub harvest_date: Option<String>,
    pub destination: Option<String>,
    pub note: Option<String>,
    pub milling_id: Option<i64>,
    pub donor_name: Option<String>,
    pub donor_phone: Option<String>,
    pub donor_address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedSnapshotDto {
    pub millings: Vec<QueuedMillingDto>,
    pub ledger_entries: Vec<QueuedLedgerDto>,
}

impl QueuedSnapshotDto {
    pub fn from_snapshot(s: &BackupSnapshot) -> Self {
        Self {
            millings: s
                .millings
                .iter()
                .map(|m| QueuedMillingDto {
                    id: m.id,
                    date: m.date.clone(),
                    end_date: m.end_date.clone(),
                    variety: m.variety.clone(),
                    paddy_kg: m.paddy_kg.map(validation::round_kg),
                    paddy_bags: m.paddy_bags,
                    rice_kg: m.rice_kg.map(validation::round_kg),
                    broken_kg: m.broken_kg.map(validation::round_kg),
                    husk_bags: m.husk_bags,
                    meter_start: m.meter_start.map(validation::round_kg),
                    meter_end: m.meter_end.map(validation::round_kg),
                    service_done: m.service_done,
                })
                .collect(),
            ledger_entries: s
                .ledger_entries
                .iter()
                .map(|e| QueuedLedgerDto {
                    id: e.id,
                    date: e.date.clone(),
                    commodity: e.commodity.db_value().to_string(),
                    delta_kg: e.delta_kg.map(validation::round_kg),
                    delta_bags: e.delta_bags,
                    kind: e.kind.db_value().to_string(),
                    variety: e.variety.clone(),
                    harvest_date: e.harvest_date.clone(),
                    destination: e.destination.clone(),
                    note: e.note.clone(),
                    milling_id: e.milling_id,
                    donor_name: e.donor_name.clone(),
                    donor_phone: e.donor_phone.clone(),
                    donor_address: e.donor_address.clone(),
                })
                .collect(),
        }
    }
}

pub struct FirebaseSyncClient {
    config: Option<SharedFirebaseConfig>,
    data_dir: PathBuf,
    editor: Arc<Mutex<Option<ActiveEditor>>>,
    events_tx: mpsc::Sender<SyncEvent>,
    events_rx: Mutex<mpsc::Receiver<SyncEvent>>,
    push_signal: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    ctx: egui::Context,
}

impl FirebaseSyncClient {
    pub fn start(data_dir: PathBuf, ctx: egui::Context) -> Arc<Self> {
        let config = SharedFirebaseConfig::load().filter(|c| c.is_configured());
        let (events_tx, events_rx) = mpsc::channel();
        let client = Arc::new(Self {
            config: config.clone(),
            data_dir,
            editor: Arc::new(Mutex::new(None)),
            events_tx,
            events_rx: Mutex::new(events_rx),
            push_signal: Arc::new(AtomicBool::new(false)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            ctx,
        });

        if let Some(cfg) = config {
            let startup_client = Arc::clone(&client);
            let cfg_clone = cfg.clone();
            thread::spawn(move || {
                startup_client.verify_startup_auth(&cfg_clone);
                startup_client.flush_pending_sync(&cfg_clone);
                startup_client.realtime_sync_loop(&cfg_clone);
            });
        }

        client
    }

    pub fn is_configured(&self) -> bool {
        self.config.is_some()
    }

    pub fn try_recv_event(&self) -> Option<SyncEvent> {
        self.events_rx.lock().ok()?.try_recv().ok()
    }

    pub fn send_password_reset_async(self: &Arc<Self>, email: String) {
        let Some(cfg) = &self.config else {
            let _ = self.events_tx.send(SyncEvent::PasswordResetResult {
                ok: false,
                error: Some("Firebase config is missing.".to_string()),
            });
            self.ctx.request_repaint();
            return;
        };

        let api_key = cfg.api_key.clone();
        let me = Arc::clone(self);
        thread::spawn(move || {
            let url = format!(
                "https://identitytoolkit.googleapis.com/v1/accounts:sendOobCode?key={}",
                api_key
            );
            let body = json!({
                "requestType": "PASSWORD_RESET",
                "email": email.trim()
            })
            .to_string();

            let Ok((status, resp)) = winhttp::http_request("POST", &url, None, Some(&body), 15_000) else {
                let _ = me.events_tx.send(SyncEvent::PasswordResetResult {
                    ok: false,
                    error: Some("Cannot reach Firebase Authentication. Check internet connection.".to_string()),
                });
                me.ctx.request_repaint();
                return;
            };

            if status == 200 {
                let _ = me.events_tx.send(SyncEvent::PasswordResetResult {
                    ok: true,
                    error: None,
                });
            } else {
                let v: Value = serde_json::from_str(&resp).unwrap_or(Value::Null);
                let msg = v
                    .pointer("/error/message")
                    .and_then(|x| x.as_str())
                    .unwrap_or("Failed to send password reset email.")
                    .to_string();
                let _ = me.events_tx.send(SyncEvent::PasswordResetResult {
                    ok: false,
                    error: Some(msg),
                });
            }
            me.ctx.request_repaint();
        });
    }

    pub fn sign_in_async(self: &Arc<Self>, email: String, password: String) {
        let Some(cfg) = self.config.clone() else {
            let _ = self.events_tx.send(SyncEvent::SignInResult {
                ok: false,
                email: None,
                error: Some("Firebase config is not set in firebase-config.json.".to_string()),
            });
            self.ctx.request_repaint();
            return;
        };

        let api_key = cfg.api_key.clone();
        let me = Arc::clone(self);
        thread::spawn(move || {
            let url = format!(
                "https://identitytoolkit.googleapis.com/v1/accounts:signInWithPassword?key={}",
                cfg.api_key
            );
            let body = json!({
                "email": email.trim(),
                "password": password,
                "returnSecureToken": true
            })
            .to_string();

            let Ok((status, resp)) = winhttp::http_request("POST", &url, None, Some(&body), 15_000) else {
                let _ = me.events_tx.send(SyncEvent::SignInResult {
                    ok: false,
                    email: None,
                    error: Some("Cannot reach Firebase Authentication. Check internet connection.".to_string()),
                });
                me.ctx.request_repaint();
                return;
            };

            let v: Value = serde_json::from_str(&resp).unwrap_or(Value::Null);
            if status != 200 {
                let msg = v
                    .pointer("/error/message")
                    .and_then(|x| x.as_str())
                    .unwrap_or("Invalid email or password.")
                    .to_string();
                let _ = me.events_tx.send(SyncEvent::SignInResult {
                    ok: false,
                    email: None,
                    error: Some(msg),
                });
                me.ctx.request_repaint();
                return;
            }

            let uid = v.get("localId").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let id_token = v.get("idToken").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let refresh_token = v.get("refreshToken").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let mail = v.get("email").and_then(|x| x.as_str()).unwrap_or(email.trim()).to_string();

            if uid.is_empty() || id_token.is_empty() {
                let _ = me.events_tx.send(SyncEvent::SignInResult {
                    ok: false,
                    email: None,
                    error: Some("Invalid auth response.".to_string()),
                });
                me.ctx.request_repaint();
                return;
            }

            // Strictly check editors/{uid} in Cloud Firestore (never write to editors)
            if check_editor_exists(&cfg.project_id, &uid, &id_token) == Some(true) {
                if let Ok(mut guard) = me.editor.lock() {
                    *guard = Some(ActiveEditor {
                        uid: uid.clone(),
                        email: mail.clone(),
                        id_token,
                        refresh_token: refresh_token.clone(),
                    });
                }
                save_auth_session(
                    &me.data_dir,
                    &StoredAuthSession {
                        uid,
                        email: mail.clone(),
                        refresh_token,
                    },
                );
                let _ = me.events_tx.send(SyncEvent::AuthUpdated {
                    is_editor: true,
                    email: Some(mail.clone()),
                    unauthorized: false,
                });
                let _ = me.events_tx.send(SyncEvent::SignInResult {
                    ok: true,
                    email: Some(mail),
                    error: None,
                });
                me.push_signal.store(true, Ordering::Relaxed);
                me.ctx.request_repaint();
            } else {
                // Not in editors/{uid} -> sign out immediately
                clear_auth_session(&me.data_dir);
                if let Ok(mut guard) = me.editor.lock() {
                    *guard = None;
                }
                let _ = me.events_tx.send(SyncEvent::SignInResult {
                    ok: false,
                    email: None,
                    error: Some("Not an authorized editor device.".to_string()),
                });
                me.ctx.request_repaint();
            }
        });
    }

    pub fn sign_out(&self) {
        clear_auth_session(&self.data_dir);
        if let Ok(mut guard) = self.editor.lock() {
            *guard = None;
        }
        let _ = self.events_tx.send(SyncEvent::AuthUpdated {
            is_editor: false,
            email: None,
            unauthorized: false,
        });
        self.ctx.request_repaint();
    }

    pub fn queue_editor_push(
        self: &Arc<Self>,
        snapshot: &BackupSnapshot,
        balances: &StockBalances,
        milled_since_service_kg: f64,
    ) {
        let Some(cfg) = self.config.clone() else {
            return;
        };
        let Some(ed) = self.editor.lock().ok().and_then(|g| g.clone()) else {
            return;
        };

        let payload = QueuedSyncPayload {
            snapshot: QueuedSnapshotDto::from_snapshot(snapshot),
            balances: QueuedBalancesDto {
                paddy_kg: validation::round_kg(balances.paddy_kg),
                paddy_bags: balances.paddy_bags,
                rice_kg: validation::round_kg(balances.rice_kg),
                broken_kg: validation::round_kg(balances.broken_kg),
                husk_bags: balances.husk_bags,
            },
            milled_since_service_kg: validation::round_kg(milled_since_service_kg),
            editor_email: ed.email,
        };
        if let Ok(json_s) = serde_json::to_string(&payload) {
            let _ = fs::create_dir_all(&self.data_dir);
            let _ = fs::write(self.pending_sync_path(), json_s);
        }

        let api_key = cfg.api_key.clone();
        let me = Arc::clone(self);
        thread::spawn(move || {
            me.flush_pending_sync(&cfg);
        });
    }

    fn pending_sync_path(&self) -> PathBuf {
        self.data_dir.join("pending_sync.json")
    }

    fn verify_startup_auth(&self, cfg: &SharedFirebaseConfig) {
        let Some(saved) = load_auth_session(&self.data_dir) else {
            return;
        };
        let Some((id_token, new_refresh)) = refresh_id_token(&cfg.api_key, &saved.refresh_token) else {
            return;
        };
        match check_editor_exists(&cfg.project_id, &saved.uid, &id_token) {
            Some(true) => {
                save_auth_session(
                    &self.data_dir,
                    &StoredAuthSession {
                        uid: saved.uid.clone(),
                        email: saved.email.clone(),
                        refresh_token: new_refresh.clone(),
                    },
                );
                if let Ok(mut guard) = self.editor.lock() {
                    *guard = Some(ActiveEditor {
                        uid: saved.uid,
                        email: saved.email.clone(),
                        id_token,
                        refresh_token: new_refresh,
                    });
                }
                let _ = self.events_tx.send(SyncEvent::AuthUpdated {
                    is_editor: true,
                    email: Some(saved.email),
                    unauthorized: false,
                });
                self.ctx.request_repaint();
            }
            Some(false) => {
                // Unauthorized! Sign out immediately and alert user.
                clear_auth_session(&self.data_dir);
                if let Ok(mut guard) = self.editor.lock() {
                    *guard = None;
                }
                let _ = self.events_tx.send(SyncEvent::AuthUpdated {
                    is_editor: false,
                    email: None,
                    unauthorized: true,
                });
                self.ctx.request_repaint();
            }
            None => {}
        }
    }

    fn flush_pending_sync(&self, cfg: &SharedFirebaseConfig) {
        let path = self.pending_sync_path();
        if !path.exists() {
            return;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            return;
        };
        let Ok(payload) = serde_json::from_str::<QueuedSyncPayload>(&raw) else {
            return;
        };

        let mut active = match self.editor.lock().ok().and_then(|g| g.clone()) {
            Some(a) => a,
            None => return,
        };

        if let Some((tok, new_ref)) = refresh_id_token(&cfg.api_key, &active.refresh_token) {
            active.id_token = tok;
            active.refresh_token = new_ref.clone();
            if let Ok(mut g) = self.editor.lock() {
                *g = Some(active.clone());
            }
        }

        if push_commit_to_firestore(cfg, &active, &payload).is_ok() {
            let _ = fs::remove_file(path);
        }
    }

    fn pull_once(&self, cfg: &SharedFirebaseConfig) {
        if let Some((snap, initialized)) = fetch_remote_snapshot(cfg) {
            let _ = self.events_tx.send(SyncEvent::RemoteSnapshot {
                snapshot: snap,
                remote_initialized: initialized,
            });
            self.ctx.request_repaint();
        }
    }

    fn pull_notices_once(&self, cfg: &SharedFirebaseConfig) {
        if let Some(notices) = fetch_remote_notices(cfg) {
            let _ = self.events_tx.send(SyncEvent::RemoteNotices(notices));
            self.ctx.request_repaint();
        }
    }

    fn pull_meter_readings_once(&self, cfg: &SharedFirebaseConfig) {
        if let Some(list) = fetch_remote_meter_readings(cfg) {
            let _ = self.events_tx.send(SyncEvent::RemoteMeterReadings(list));
            self.ctx.request_repaint();
        }
    }

    fn pull_aramaya_needs_once(&self, cfg: &SharedFirebaseConfig) {
        if let Some(list) = fetch_remote_aramaya_needs(cfg) {
            let _ = self.events_tx.send(SyncEvent::RemoteAramayaNeeds(list));
            self.ctx.request_repaint();
        }
    }

    pub fn upsert_aramaya_need_async(self: &Arc<Self>, need: AramayaRiceNeed, count: usize) {
        let Some(cfg) = self.config.clone() else {
            return;
        };
        let me = Arc::clone(self);
        thread::spawn(move || {
            let Some(mut active) = me.editor.lock().ok().and_then(|g| g.clone()) else {
                let _ = me.events_tx.send(SyncEvent::AramayaNeedOpResult {
                    ok: false,
                    error: Some("Sign in as editor to save Aramaya rice needs.".to_string()),
                });
                me.ctx.request_repaint();
                return;
            };
            if let Some((tok, new_ref)) = refresh_id_token(&cfg.api_key, &active.refresh_token) {
                active.id_token = tok;
                active.refresh_token = new_ref;
                if let Ok(mut g) = me.editor.lock() {
                    *g = Some(active.clone());
                }
            }
            let res = push_aramaya_need_commit(&cfg, &active, Some(&need), None, count);
            let _ = me.events_tx.send(SyncEvent::AramayaNeedOpResult {
                ok: res.is_ok(),
                error: res.err(),
            });
            me.ctx.request_repaint();
        });
    }

    pub fn delete_aramaya_need_async(self: &Arc<Self>, id: String, count: usize) {
        let Some(cfg) = self.config.clone() else {
            return;
        };
        let me = Arc::clone(self);
        thread::spawn(move || {
            let Some(mut active) = me.editor.lock().ok().and_then(|g| g.clone()) else {
                let _ = me.events_tx.send(SyncEvent::AramayaNeedOpResult {
                    ok: false,
                    error: Some("Sign in as editor to remove Aramaya rice needs.".to_string()),
                });
                me.ctx.request_repaint();
                return;
            };
            if let Some((tok, new_ref)) = refresh_id_token(&cfg.api_key, &active.refresh_token) {
                active.id_token = tok;
                active.refresh_token = new_ref;
                if let Ok(mut g) = me.editor.lock() {
                    *g = Some(active.clone());
                }
            }
            let res = push_aramaya_need_commit(&cfg, &active, None, Some(&id), count);
            let _ = me.events_tx.send(SyncEvent::AramayaNeedOpResult {
                ok: res.is_ok(),
                error: res.err(),
            });
            me.ctx.request_repaint();
        });
    }

    pub fn upsert_meter_reading_async(self: &Arc<Self>, reading: MeterReading, count: usize) {
        let Some(cfg) = self.config.clone() else {
            return;
        };
        let me = Arc::clone(self);
        thread::spawn(move || {
            let Some(mut active) = me.editor.lock().ok().and_then(|g| g.clone()) else {
                let _ = me.events_tx.send(SyncEvent::MeterReadingOpResult {
                    ok: false,
                    error: Some("Sign in as editor to save meter readings.".to_string()),
                });
                me.ctx.request_repaint();
                return;
            };
            if let Some((tok, new_ref)) = refresh_id_token(&cfg.api_key, &active.refresh_token) {
                active.id_token = tok;
                active.refresh_token = new_ref;
                if let Ok(mut g) = me.editor.lock() {
                    *g = Some(active.clone());
                }
            }
            let res = push_meter_reading_commit(&cfg, &active, Some(&reading), None, count);
            let _ = me.events_tx.send(SyncEvent::MeterReadingOpResult {
                ok: res.is_ok(),
                error: res.err(),
            });
            me.ctx.request_repaint();
        });
    }

    pub fn delete_meter_reading_async(self: &Arc<Self>, id: String, count: usize) {
        let Some(cfg) = self.config.clone() else {
            return;
        };
        let me = Arc::clone(self);
        thread::spawn(move || {
            let Some(mut active) = me.editor.lock().ok().and_then(|g| g.clone()) else {
                let _ = me.events_tx.send(SyncEvent::MeterReadingOpResult {
                    ok: false,
                    error: Some("Sign in as editor to delete meter readings.".to_string()),
                });
                me.ctx.request_repaint();
                return;
            };
            if let Some((tok, new_ref)) = refresh_id_token(&cfg.api_key, &active.refresh_token) {
                active.id_token = tok;
                active.refresh_token = new_ref;
                if let Ok(mut g) = me.editor.lock() {
                    *g = Some(active.clone());
                }
            }
            let res = push_meter_reading_commit(&cfg, &active, None, Some(&id), count);
            let _ = me.events_tx.send(SyncEvent::MeterReadingOpResult {
                ok: res.is_ok(),
                error: res.err(),
            });
            me.ctx.request_repaint();
        });
    }

    pub fn upsert_notice_async(self: &Arc<Self>, notice: StoreNotice, open_count: usize) {
        let Some(cfg) = self.config.clone() else {
            return;
        };
        let me = Arc::clone(self);
        thread::spawn(move || {
            let Some(mut active) = me.editor.lock().ok().and_then(|g| g.clone()) else {
                let _ = me.events_tx.send(SyncEvent::NoticeOpResult {
                    ok: false,
                    error: Some("Sign in as editor to post notices.".to_string()),
                });
                me.ctx.request_repaint();
                return;
            };
            if let Some((tok, new_ref)) = refresh_id_token(&cfg.api_key, &active.refresh_token) {
                active.id_token = tok;
                active.refresh_token = new_ref;
                if let Ok(mut g) = me.editor.lock() {
                    *g = Some(active.clone());
                }
            }
            let res = push_notice_commit(&cfg, &active, Some(&notice), None, open_count);
            let _ = me.events_tx.send(SyncEvent::NoticeOpResult {
                ok: res.is_ok(),
                error: res.err(),
            });
            me.ctx.request_repaint();
        });
    }

    pub fn delete_notice_async(self: &Arc<Self>, notice_id: String, open_count: usize) {
        let Some(cfg) = self.config.clone() else {
            return;
        };
        let me = Arc::clone(self);
        thread::spawn(move || {
            let Some(mut active) = me.editor.lock().ok().and_then(|g| g.clone()) else {
                let _ = me.events_tx.send(SyncEvent::NoticeOpResult {
                    ok: false,
                    error: Some("Sign in as editor to delete notices.".to_string()),
                });
                me.ctx.request_repaint();
                return;
            };
            if let Some((tok, new_ref)) = refresh_id_token(&cfg.api_key, &active.refresh_token) {
                active.id_token = tok;
                active.refresh_token = new_ref;
                if let Ok(mut g) = me.editor.lock() {
                    *g = Some(active.clone());
                }
            }
            let res = push_notice_commit(&cfg, &active, None, Some(&notice_id), open_count);
            let _ = me.events_tx.send(SyncEvent::NoticeOpResult {
                ok: res.is_ok(),
                error: res.err(),
            });
            me.ctx.request_repaint();
        });
    }

    /// Lightweight live sync loop: polls tiny `stock/balances` and `meta/notices_state` `updateTime`
    /// markers every 3s (plus a safety full check every 30s) and immediately fetches & pushes updates.
    fn realtime_sync_loop(&self, cfg: &SharedFirebaseConfig) {
        let mut last_marker: Option<String> = None;
        let mut last_notice_marker: Option<String> = None;
        let mut last_meter_marker: Option<String> = None;
        let mut last_aramaya_marker: Option<String> = None;
        let mut ticks_since_full = 10u32;

        while !self.stop_flag.load(Ordering::Relaxed) {
            self.flush_pending_sync(cfg);

            let marker = fetch_balances_update_marker(&cfg.project_id, &cfg.api_key);
            let marker_changed = match (&last_marker, &marker) {
                (Some(prev), Some(curr)) => prev != curr,
                (None, Some(_)) => true,
                _ => false,
            };

            let n_marker = fetch_notices_update_marker(&cfg.project_id, &cfg.api_key);
            let n_marker_changed = match (&last_notice_marker, &n_marker) {
                (Some(prev), Some(curr)) => prev != curr,
                (None, Some(_)) => true,
                _ => false,
            };

            let mr_marker = fetch_meter_readings_update_marker(&cfg.project_id, &cfg.api_key);
            let mr_marker_changed = match (&last_meter_marker, &mr_marker) {
                (Some(prev), Some(curr)) => prev != curr,
                (None, Some(_)) => true,
                _ => false,
            };

            let ar_marker = fetch_aramaya_needs_update_marker(&cfg.project_id, &cfg.api_key);
            let ar_marker_changed = match (&last_aramaya_marker, &ar_marker) {
                (Some(prev), Some(curr)) => prev != curr,
                (None, Some(_)) => true,
                _ => false,
            };

            let full_tick = ticks_since_full >= 10;
            if marker_changed || full_tick {
                if let Some(m) = marker {
                    last_marker = Some(m);
                }
                self.pull_once(cfg);
            }
            if n_marker_changed || full_tick {
                if let Some(nm) = n_marker {
                    last_notice_marker = Some(nm);
                }
                self.pull_notices_once(cfg);
            }
            if mr_marker_changed || full_tick {
                if let Some(mm) = mr_marker {
                    last_meter_marker = Some(mm);
                }
                self.pull_meter_readings_once(cfg);
            }
            if ar_marker_changed || full_tick {
                if let Some(am) = ar_marker {
                    last_aramaya_marker = Some(am);
                }
                self.pull_aramaya_needs_once(cfg);
            }
            if marker_changed || n_marker_changed || mr_marker_changed || ar_marker_changed || full_tick {
                ticks_since_full = 0;
            } else {
                ticks_since_full += 1;
            }

            // Sleep 3s in small slices so app exit stays instantaneous
            for _ in 0..6 {
                if self.stop_flag.load(Ordering::Relaxed) {
                    return;
                }
                thread::sleep(Duration::from_millis(500));
            }
        }
    }
}

fn fetch_aramaya_needs_update_marker(project_id: &str, api_key: &str) -> Option<String> {
    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents/stores/main/meta/aramaya_needs_state?key={}",
        project_id, api_key
    );
    let (status, resp) = winhttp::http_request("GET", &url, None, None, 8_000).ok()?;
    if status != 200 {
        return None;
    }
    let v: Value = serde_json::from_str(&resp).ok()?;
    v.get("updateTime")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
}

fn fetch_remote_aramaya_needs(cfg: &SharedFirebaseConfig) -> Option<Vec<AramayaRiceNeed>> {
    let docs = list_collection_docs(&cfg.project_id, &cfg.api_key, "aramaya_needs")?;
    let mut out = Vec::new();
    for doc in docs {
        if let Some(an) = parse_fs_aramaya_need(&doc) {
            out.push(an);
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Some(out)
}

fn parse_fs_aramaya_need(doc: &Value) -> Option<AramayaRiceNeed> {
    let fields = doc.get("fields")?.as_object()?;
    let id = read_fs_str(fields, "id").or_else(|| {
        doc.get("name")
            .and_then(|v| v.as_str())
            .and_then(|p| p.rsplit('/').next())
            .map(|s| s.to_string())
    })?;
    let kg = read_fs_opt_double(fields, "kg")?;
    if kg <= 0.0 {
        return None;
    }
    Some(AramayaRiceNeed {
        id,
        kg: crate::validation::round_kg(kg),
        date: read_fs_str(fields, "date").filter(|d| crate::validation::is_valid_iso_date(d)),
        note: read_fs_str(fields, "note"),
        updated_at: read_fs_int(fields, "updatedAt").unwrap_or(0),
        status: AramayaNeedStatus::from_db(
            read_fs_str(fields, "status").as_deref().unwrap_or("OPEN"),
        ),
        priority: NoticePriority::from_db(
            read_fs_str(fields, "priority").as_deref().unwrap_or("NORMAL"),
        ),
        due_date: read_fs_str(fields, "dueDate").filter(|d| crate::validation::is_valid_iso_date(d)),
        variety: read_fs_str(fields, "variety"),
        requested_by: read_fs_str(fields, "requestedBy"),
        fulfilled_kg: read_fs_opt_double(fields, "fulfilledKg")
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(crate::validation::round_kg),
        fulfilled_date: read_fs_str(fields, "fulfilledDate")
            .filter(|d| crate::validation::is_valid_iso_date(d)),
        fulfilled_by: read_fs_str(fields, "fulfilledBy"),
        fulfilled_at: read_fs_int(fields, "fulfilledAt"),
        fulfilled_note: read_fs_str(fields, "fulfilledNote"),
    })
}

fn push_aramaya_need_commit(
    cfg: &SharedFirebaseConfig,
    editor: &ActiveEditor,
    upsert: Option<&AramayaRiceNeed>,
    delete_id: Option<&str>,
    count: usize,
) -> Result<(), String> {
    let db_prefix = format!(
        "projects/{}/databases/(default)/documents/stores/main",
        cfg.project_id
    );
    let commit_url = format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents:commit?key={}",
        cfg.project_id, cfg.api_key
    );
    let mut writes: Vec<Value> = Vec::new();
    if let Some(an) = upsert {
        let mut f = Map::new();
        f.insert("id".into(), fs_str(&an.id));
        f.insert("kg".into(), fs_double(crate::validation::round_kg(an.kg)));
        f.insert("date".into(), fs_opt_str(an.date.as_deref()));
        f.insert("note".into(), fs_opt_str(an.note.as_deref()));
        f.insert("updatedAt".into(), fs_int(an.updated_at));
        f.insert("status".into(), fs_str(an.status.db_value()));
        f.insert("priority".into(), fs_str(an.priority.db_value()));
        f.insert("dueDate".into(), fs_opt_str(an.due_date.as_deref()));
        f.insert("variety".into(), fs_opt_str(an.variety.as_deref()));
        f.insert("requestedBy".into(), fs_opt_str(an.requested_by.as_deref()));
        f.insert(
            "fulfilledKg".into(),
            fs_opt_double(an.fulfilled_kg.map(crate::validation::round_kg)),
        );
        f.insert("fulfilledDate".into(), fs_opt_str(an.fulfilled_date.as_deref()));
        f.insert("fulfilledBy".into(), fs_opt_str(an.fulfilled_by.as_deref()));
        f.insert("fulfilledAt".into(), fs_opt_int(an.fulfilled_at));
        f.insert("fulfilledNote".into(), fs_opt_str(an.fulfilled_note.as_deref()));
        writes.push(json!({
            "update": {
                "name": format!("{}/aramaya_needs/{}", db_prefix, an.id),
                "fields": f
            }
        }));
    } else if let Some(id) = delete_id {
        writes.push(json!({
            "delete": format!("{}/aramaya_needs/{}", db_prefix, id)
        }));
    }
    let mut mf = Map::new();
    mf.insert("count".into(), fs_int(count as i64));
    writes.push(fs_write_with_server_time(
        &format!("{}/meta/aramaya_needs_state", db_prefix),
        mf,
    ));
    let body = json!({ "writes": writes }).to_string();
    let (status, resp) =
        winhttp::http_request("POST", &commit_url, Some(&editor.id_token), Some(&body), 15_000)?;
    if status != 200 {
        return Err(format!("Firestore aramaya need commit {} failed: {}", status, resp));
    }
    Ok(())
}

fn fetch_meter_readings_update_marker(project_id: &str, api_key: &str) -> Option<String> {
    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents/stores/main/meta/meter_readings_state?key={}",
        project_id, api_key
    );
    let (status, resp) = winhttp::http_request("GET", &url, None, None, 8_000).ok()?;
    if status != 200 {
        return None;
    }
    let v: Value = serde_json::from_str(&resp).ok()?;
    v.get("updateTime")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
}

fn fetch_remote_meter_readings(cfg: &SharedFirebaseConfig) -> Option<Vec<MeterReading>> {
    let docs = list_collection_docs(&cfg.project_id, &cfg.api_key, "meter_readings")?;
    let mut out = Vec::new();
    for doc in docs {
        if let Some(mr) = parse_fs_meter_reading(&doc) {
            out.push(mr);
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Some(out)
}

fn parse_fs_meter_reading(doc: &Value) -> Option<MeterReading> {
    let fields = doc.get("fields")?.as_object()?;
    let id = read_fs_str(fields, "id").or_else(|| {
        doc.get("name")
            .and_then(|v| v.as_str())
            .and_then(|p| p.rsplit('/').next())
            .map(|s| s.to_string())
    })?;
    let start_date = read_fs_str(fields, "startDate")?;
    if !crate::validation::is_valid_iso_date(&start_date) {
        return None;
    }
    let kwh = read_fs_opt_double(fields, "kwh")?;
    if kwh <= 0.0 {
        return None;
    }
    Some(MeterReading {
        id,
        start_date,
        end_date: read_fs_str(fields, "endDate").filter(|d| crate::validation::is_valid_iso_date(d)),
        meter_start: read_fs_opt_double(fields, "meterStart"),
        meter_end: read_fs_opt_double(fields, "meterEnd"),
        kwh: crate::validation::round_kg(kwh),
        rice_kg: read_fs_opt_double(fields, "riceKg")
            .filter(|&v| v.is_finite() && v >= 0.0)
            .map(crate::validation::round_kg),
        note: read_fs_str(fields, "note"),
        updated_at: read_fs_int(fields, "updatedAt").unwrap_or(0),
    })
}

fn push_meter_reading_commit(
    cfg: &SharedFirebaseConfig,
    editor: &ActiveEditor,
    upsert: Option<&MeterReading>,
    delete_id: Option<&str>,
    count: usize,
) -> Result<(), String> {
    let db_prefix = format!(
        "projects/{}/databases/(default)/documents/stores/main",
        cfg.project_id
    );
    let commit_url = format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents:commit?key={}",
        cfg.project_id, cfg.api_key
    );
    let mut writes: Vec<Value> = Vec::new();
    if let Some(mr) = upsert {
        let mut f = Map::new();
        f.insert("id".into(), fs_str(&mr.id));
        f.insert("startDate".into(), fs_str(&mr.start_date));
        f.insert("endDate".into(), fs_opt_str(mr.end_date.as_deref()));
        f.insert(
            "meterStart".into(),
            match mr.meter_start {
                Some(v) => fs_double(crate::validation::round_kg(v)),
                None => json!({ "nullValue": Value::Null }),
            },
        );
        f.insert(
            "meterEnd".into(),
            match mr.meter_end {
                Some(v) => fs_double(crate::validation::round_kg(v)),
                None => json!({ "nullValue": Value::Null }),
            },
        );
        f.insert("kwh".into(), fs_double(crate::validation::round_kg(mr.kwh)));
        f.insert(
            "riceKg".into(),
            match mr.rice_kg {
                Some(v) => fs_double(crate::validation::round_kg(v)),
                None => json!({ "nullValue": Value::Null }),
            },
        );
        f.insert("note".into(), fs_opt_str(mr.note.as_deref()));
        f.insert("updatedAt".into(), fs_int(mr.updated_at));
        writes.push(json!({
            "update": {
                "name": format!("{}/meter_readings/{}", db_prefix, mr.id),
                "fields": f
            }
        }));
    } else if let Some(id) = delete_id {
        writes.push(json!({
            "delete": format!("{}/meter_readings/{}", db_prefix, id)
        }));
    }
    let mut mf = Map::new();
    mf.insert("count".into(), fs_int(count as i64));
    writes.push(fs_write_with_server_time(
        &format!("{}/meta/meter_readings_state", db_prefix),
        mf,
    ));
    let body = json!({ "writes": writes }).to_string();
    let (status, resp) =
        winhttp::http_request("POST", &commit_url, Some(&editor.id_token), Some(&body), 15_000)?;
    if status != 200 {
        return Err(format!("Firestore meter reading commit {} failed: {}", status, resp));
    }
    Ok(())
}

fn fetch_notices_update_marker(project_id: &str, api_key: &str) -> Option<String> {
    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents/stores/main/meta/notices_state?key={}",
        project_id, api_key
    );
    let (status, resp) = winhttp::http_request("GET", &url, None, None, 8_000).ok()?;
    if status != 200 {
        return None;
    }
    let v: Value = serde_json::from_str(&resp).ok()?;
    v.get("updateTime")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
}

fn fetch_balances_update_marker(project_id: &str, api_key: &str) -> Option<String> {
    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents/stores/main/stock/balances?key={}",
        project_id, api_key
    );
    let (status, resp) = winhttp::http_request("GET", &url, None, None, 8_000).ok()?;
    if status != 200 {
        return None;
    }
    let v: Value = serde_json::from_str(&resp).ok()?;
    v.get("updateTime")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
}

fn check_editor_exists(project_id: &str, uid: &str, id_token: &str) -> Option<bool> {
    let url = format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents/editors/{}",
        project_id, uid
    );
    match winhttp::http_request("GET", &url, Some(id_token), None, 10_000) {
        Ok((200, _)) => Some(true),
        Ok((403, _)) | Ok((404, _)) => Some(false),
        _ => None,
    }
}

fn refresh_id_token(api_key: &str, refresh_token: &str) -> Option<(String, String)> {
    let url = format!("https://securetoken.googleapis.com/v1/token?key={}", api_key);
    let body = json!({
        "grant_type": "refresh_token",
        "refresh_token": refresh_token
    })
    .to_string();
    let (status, resp) = winhttp::http_request("POST", &url, None, Some(&body), 10_000).ok()?;
    if status != 200 {
        return None;
    }
    let v: Value = serde_json::from_str(&resp).ok()?;
    let id_t = v.get("id_token")?.as_str()?.to_string();
    let ref_t = v
        .get("refresh_token")
        .and_then(|x| x.as_str())
        .unwrap_or(refresh_token)
        .to_string();
    Some((id_t, ref_t))
}

fn list_collection_docs(project_id: &str, api_key: &str, subcollection: &str) -> Option<Vec<Value>> {
    let mut docs = Vec::new();
    let mut page_token: Option<String> = None;
    loop {
        let mut url = format!(
            "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents/stores/main/{}?pageSize=500&key={}",
            project_id, subcollection, api_key
        );
        if let Some(pt) = &page_token {
            url.push_str(&format!("&pageToken={}", pt));
        }
        let (status, resp) = winhttp::http_request("GET", &url, None, None, 12_000).ok()?;
        if status != 200 {
            return None;
        }
        let v: Value = serde_json::from_str(&resp).ok()?;
        if let Some(arr) = v.get("documents").and_then(|x| x.as_array()) {
            docs.extend(arr.iter().cloned());
        }
        match v.get("nextPageToken").and_then(|x| x.as_str()) {
            Some(tok) if !tok.is_empty() => page_token = Some(tok.to_string()),
            _ => break,
        }
    }
    Some(docs)
}

fn fetch_remote_snapshot(cfg: &SharedFirebaseConfig) -> Option<(BackupSnapshot, bool)> {
    let bal_url = format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents/stores/main/stock/balances?key={}",
        cfg.project_id, cfg.api_key
    );
    let (bal_status, _) = winhttp::http_request("GET", &bal_url, None, None, 10_000).ok()?;
    let remote_initialized = bal_status == 200;

    let m_docs = list_collection_docs(&cfg.project_id, &cfg.api_key, "millings")?;
    let l_docs = list_collection_docs(&cfg.project_id, &cfg.api_key, "ledger")?;

    let mut millings = Vec::new();
    for doc in m_docs {
        if let Some(m) = parse_fs_milling(&doc) {
            millings.push(m);
        }
    }
    millings.sort_by_key(|m| m.id);

    let mut ledger_entries = Vec::new();
    for doc in l_docs {
        if let Some(e) = parse_fs_ledger(&doc) {
            ledger_entries.push(e);
        }
    }
    ledger_entries.sort_by_key(|e| e.id);

    // Enforce consistent milling/ledger sets
    let m_ids: HashSet<i64> = millings.iter().map(|m| m.id).collect();
    for e in &ledger_entries {
        if let Some(mid) = e.milling_id {
            if !m_ids.contains(&mid) {
                return None;
            }
        }
    }

    Some((
        BackupSnapshot {
            millings,
            ledger_entries,
            notices: Vec::new(),
            includes_notices: false,
            meter_readings: Vec::new(),
            includes_meter_readings: false,
            aramaya_needs: Vec::new(),
            includes_aramaya_needs: false,
        },
        remote_initialized,
    ))
}

fn fetch_remote_notices(cfg: &SharedFirebaseConfig) -> Option<Vec<StoreNotice>> {
    let docs = list_collection_docs(&cfg.project_id, &cfg.api_key, "notices")?;
    let mut out = Vec::new();
    for doc in docs {
        if let Some(n) = parse_fs_notice(&doc) {
            out.push(n);
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Some(out)
}

fn parse_fs_notice(doc: &Value) -> Option<StoreNotice> {
    let fields = doc.get("fields")?.as_object()?;
    let id = read_fs_str(fields, "id").or_else(|| {
        doc.get("name")
            .and_then(|v| v.as_str())
            .and_then(|p| p.rsplit('/').next())
            .map(|s| s.to_string())
    })?;
    let title = read_fs_str(fields, "title")?;
    if title.trim().is_empty() {
        return None;
    }
    Some(StoreNotice {
        id,
        title,
        note: read_fs_str(fields, "note"),
        priority: NoticePriority::from_db(
            read_fs_str(fields, "priority").as_deref().unwrap_or("NORMAL"),
        ),
        status: NoticeStatus::from_db(
            read_fs_str(fields, "status").as_deref().unwrap_or("OPEN"),
        ),
        created_by: read_fs_str(fields, "createdBy"),
        created_at: read_fs_int(fields, "createdAt").unwrap_or(0),
        updated_at: read_fs_int(fields, "updatedAt").unwrap_or(0),
        resolved_by: read_fs_str(fields, "resolvedBy"),
        resolved_at: read_fs_int(fields, "resolvedAt"),
        resolved_note: read_fs_str(fields, "resolvedNote"),
    })
}

fn push_notice_commit(
    cfg: &SharedFirebaseConfig,
    editor: &ActiveEditor,
    upsert: Option<&StoreNotice>,
    delete_id: Option<&str>,
    open_count: usize,
) -> Result<(), String> {
    let db_prefix = format!(
        "projects/{}/databases/(default)/documents/stores/main",
        cfg.project_id
    );
    let commit_url = format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents:commit",
        cfg.project_id
    );
    let mut writes: Vec<Value> = Vec::new();
    if let Some(n) = upsert {
        let mut f = Map::new();
        f.insert("id".into(), fs_str(&n.id));
        f.insert("title".into(), fs_str(&n.title));
        f.insert("note".into(), fs_opt_str(n.note.as_deref()));
        f.insert("priority".into(), fs_str(n.priority.db_value()));
        f.insert("status".into(), fs_str(n.status.db_value()));
        f.insert("createdBy".into(), fs_opt_str(n.created_by.as_deref()));
        f.insert("createdAt".into(), fs_int(n.created_at));
        f.insert("updatedAt".into(), fs_int(n.updated_at));
        f.insert("resolvedBy".into(), fs_opt_str(n.resolved_by.as_deref()));
        f.insert("resolvedAt".into(), fs_opt_int(n.resolved_at));
        f.insert("resolvedNote".into(), fs_opt_str(n.resolved_note.as_deref()));
        writes.push(json!({
            "update": {
                "name": format!("{}/notices/{}", db_prefix, n.id),
                "fields": f
            }
        }));
    } else if let Some(id) = delete_id {
        writes.push(json!({
            "delete": format!("{}/notices/{}", db_prefix, id)
        }));
    }
    let mut mf = Map::new();
    mf.insert("openCount".into(), fs_int(open_count as i64));
    writes.push(fs_write_with_server_time(
        &format!("{}/meta/notices_state", db_prefix),
        mf,
    ));

    let body = json!({ "writes": writes }).to_string();
    let (status, resp) =
        winhttp::http_request("POST", &commit_url, Some(&editor.id_token), Some(&body), 15_000)?;
    if status != 200 {
        return Err(format!("Firestore notice commit {} failed: {}", status, resp));
    }
    Ok(())
}

fn push_commit_to_firestore(
    cfg: &SharedFirebaseConfig,
    editor: &ActiveEditor,
    payload: &QueuedSyncPayload,
) -> Result<(), String> {
    let db_prefix = format!(
        "projects/{}/databases/(default)/documents/stores/main",
        cfg.project_id
    );
    let commit_url = format!(
        "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents:commit?key={}",
        cfg.project_id, cfg.api_key
    );

    let existing_m: Vec<String> = list_collection_docs(&cfg.project_id, &cfg.api_key, "millings")
        .unwrap_or_default()
        .iter()
        .filter_map(|d| d.get("name").and_then(|x| x.as_str()).map(|s| s.to_string()))
        .collect();
    let existing_l: Vec<String> = list_collection_docs(&cfg.project_id, &cfg.api_key, "ledger")
        .unwrap_or_default()
        .iter()
        .filter_map(|d| d.get("name").and_then(|x| x.as_str()).map(|s| s.to_string()))
        .collect();

    let mut writes: Vec<Value> = Vec::new();

    // 1. Stock balances summary
    let mut bal_fields = Map::new();
    bal_fields.insert("paddyKg".into(), fs_double(payload.balances.paddy_kg));
    bal_fields.insert("paddyBags".into(), fs_int(payload.balances.paddy_bags));
    bal_fields.insert("riceKg".into(), fs_double(payload.balances.rice_kg));
    bal_fields.insert("brokenKg".into(), fs_double(payload.balances.broken_kg));
    bal_fields.insert("huskBags".into(), fs_int(payload.balances.husk_bags));
    bal_fields.insert(
        "milledSinceLastServiceKg".into(),
        fs_double(payload.milled_since_service_kg),
    );
    bal_fields.insert("updatedBy".into(), fs_str(&payload.editor_email));
    writes.push(fs_write_with_server_time(
        &format!("{}/stock/balances", db_prefix),
        bal_fields,
    ));

    // 2. Delete removed millings & ledger docs
    let local_m_names: HashSet<String> = payload
        .snapshot
        .millings
        .iter()
        .map(|m| format!("{}/millings/{}", db_prefix, m.id))
        .collect();
    for old_name in existing_m {
        if !local_m_names.contains(&old_name) {
            writes.push(json!({ "delete": old_name }));
        }
    }

    let local_l_ids: HashSet<i64> = payload.snapshot.ledger_entries.iter().map(|e| e.id).collect();
    for old_name in existing_l {
        if let Some(id_part) = old_name.rsplit('/').next() {
            if let Ok(id_num) = id_part.parse::<i64>() {
                if !local_l_ids.contains(&id_num) {
                    writes.push(json!({ "delete": old_name }));
                    writes.push(json!({ "delete": format!("{}/purchases/ledger_{}", db_prefix, id_num) }));
                    writes.push(json!({ "delete": format!("{}/sales/ledger_{}", db_prefix, id_num) }));
                }
            }
        }
    }

    // 3. Upsert millings
    for m in &payload.snapshot.millings {
        let mut f = Map::new();
        f.insert("id".into(), fs_int(m.id));
        f.insert("date".into(), fs_opt_str(m.date.as_deref()));
        f.insert("endDate".into(), fs_opt_str(m.end_date.as_deref()));
        f.insert("variety".into(), fs_opt_str(m.variety.as_deref()));
        f.insert("paddyKg".into(), fs_opt_double(m.paddy_kg));
        f.insert("paddyBags".into(), fs_opt_int(m.paddy_bags));
        f.insert("riceKg".into(), fs_opt_double(m.rice_kg));
        f.insert("brokenKg".into(), fs_opt_double(m.broken_kg));
        f.insert("huskBags".into(), fs_opt_int(m.husk_bags));
        f.insert("meterStart".into(), fs_opt_double(m.meter_start));
        f.insert("meterEnd".into(), fs_opt_double(m.meter_end));
        f.insert("serviceDone".into(), json!({ "booleanValue": m.service_done }));
        f.insert("updatedBy".into(), fs_str(&payload.editor_email));
        writes.push(fs_write_with_server_time(
            &format!("{}/millings/{}", db_prefix, m.id),
            f,
        ));
    }

    // 4. Upsert ledger + purchases/sales/farmers mirrors
    for e in &payload.snapshot.ledger_entries {
        let mut f = Map::new();
        f.insert("id".into(), fs_int(e.id));
        f.insert("date".into(), fs_opt_str(e.date.as_deref()));
        f.insert("commodity".into(), fs_str(&e.commodity));
        f.insert("deltaKg".into(), fs_opt_double(e.delta_kg));
        f.insert("deltaBags".into(), fs_opt_int(e.delta_bags));
        f.insert("kind".into(), fs_str(&e.kind));
        f.insert("variety".into(), fs_opt_str(e.variety.as_deref()));
        f.insert("harvestDate".into(), fs_opt_str(e.harvest_date.as_deref()));
        f.insert("destination".into(), fs_opt_str(e.destination.as_deref()));
        f.insert("note".into(), fs_opt_str(e.note.as_deref()));
        f.insert("millingId".into(), fs_opt_int(e.milling_id));
        f.insert("donorName".into(), fs_opt_str(e.donor_name.as_deref()));
        f.insert("donorPhone".into(), fs_opt_str(e.donor_phone.as_deref()));
        f.insert("donorAddress".into(), fs_opt_str(e.donor_address.as_deref()));
        f.insert("updatedBy".into(), fs_str(&payload.editor_email));
        writes.push(fs_write_with_server_time(
            &format!("{}/ledger/{}", db_prefix, e.id),
            f,
        ));

        if e.kind == "PADDY_IN" {
            let mut pf = Map::new();
            pf.insert("ledgerId".into(), fs_int(e.id));
            pf.insert("date".into(), fs_opt_str(e.date.as_deref()));
            pf.insert("variety".into(), fs_opt_str(e.variety.as_deref()));
            pf.insert("kg".into(), fs_opt_double(e.delta_kg));
            pf.insert("bags".into(), fs_opt_int(e.delta_bags));
            pf.insert("donorName".into(), fs_opt_str(e.donor_name.as_deref()));
            pf.insert("donorPhone".into(), fs_opt_str(e.donor_phone.as_deref()));
            pf.insert("donorAddress".into(), fs_opt_str(e.donor_address.as_deref()));
            pf.insert("note".into(), fs_opt_str(e.note.as_deref()));
            pf.insert("updatedBy".into(), fs_str(&payload.editor_email));
            writes.push(fs_write_with_server_time(
                &format!("{}/purchases/ledger_{}", db_prefix, e.id),
                pf,
            ));

            if let Some(dn) = &e.donor_name {
                let trimmed = dn.trim();
                if !trimmed.is_empty() {
                    let key: String = trimmed
                        .to_lowercase()
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                        .collect();
                    let key = key.trim_matches('_');
                    let farmer_id = if key.is_empty() {
                        format!("donor_{}", e.id)
                    } else {
                        key.to_string()
                    };
                    let mut ff = Map::new();
                    ff.insert("name".into(), fs_str(trimmed));
                    ff.insert("phone".into(), fs_opt_str(e.donor_phone.as_deref()));
                    ff.insert("address".into(), fs_opt_str(e.donor_address.as_deref()));
                    ff.insert("lastDate".into(), fs_opt_str(e.date.as_deref()));
                    ff.insert("updatedBy".into(), fs_str(&payload.editor_email));
                    writes.push(fs_write_with_server_time(
                        &format!("{}/farmers/{}", db_prefix, farmer_id),
                        ff,
                    ));
                }
            }
        } else if matches!(e.kind.as_str(), "RICE_IN" | "RICE_OUT" | "BROKEN_OUT" | "HUSK_OUT") {
            let mut sf = Map::new();
            sf.insert("ledgerId".into(), fs_int(e.id));
            sf.insert("date".into(), fs_opt_str(e.date.as_deref()));
            sf.insert("kind".into(), fs_str(&e.kind));
            sf.insert("commodity".into(), fs_str(&e.commodity));
            sf.insert("deltaKg".into(), fs_opt_double(e.delta_kg));
            sf.insert("deltaBags".into(), fs_opt_int(e.delta_bags));
            sf.insert("destination".into(), fs_opt_str(e.destination.as_deref()));
            sf.insert("note".into(), fs_opt_str(e.note.as_deref()));
            sf.insert("updatedBy".into(), fs_str(&payload.editor_email));
            writes.push(fs_write_with_server_time(
                &format!("{}/sales/ledger_{}", db_prefix, e.id),
                sf,
            ));
        }
    }

    for chunk in writes.chunks(350) {
        let body = json!({ "writes": chunk }).to_string();
        let (status, resp) =
            winhttp::http_request("POST", &commit_url, Some(&editor.id_token), Some(&body), 15_000)?;
        if status != 200 {
            return Err(format!("Firestore commit {} failed: {}", status, resp));
        }
    }
    Ok(())
}

fn fs_write_with_server_time(name: &str, fields: Map<String, Value>) -> Value {
    json!({
        "update": {
            "name": name,
            "fields": fields
        },
        "updateTransforms": [
            {
                "fieldPath": "updatedAt",
                "setToServerValue": "REQUEST_TIME"
            }
        ]
    })
}

fn fs_str(s: &str) -> Value {
    json!({ "stringValue": s })
}

fn fs_opt_str(s: Option<&str>) -> Value {
    match s {
        Some(v) if !v.is_empty() => json!({ "stringValue": v }),
        _ => json!({ "nullValue": null }),
    }
}

fn fs_int(v: i64) -> Value {
    json!({ "integerValue": v.to_string() })
}

fn fs_opt_int(v: Option<i64>) -> Value {
    match v {
        Some(n) => fs_int(n),
        None => json!({ "nullValue": null }),
    }
}

fn fs_double(v: f64) -> Value {
    json!({ "doubleValue": validation::round_kg(v) })
}

fn fs_opt_double(v: Option<f64>) -> Value {
    match v {
        Some(d) => fs_double(d),
        None => json!({ "nullValue": null }),
    }
}

fn read_fs_int(fields: &Map<String, Value>, key: &str) -> Option<i64> {
    let f = fields.get(key)?;
    if let Some(s) = f.get("integerValue").and_then(|x| x.as_str()) {
        return s.parse::<i64>().ok();
    }
    f.get("integerValue").and_then(|x| x.as_i64())
}

fn read_fs_opt_double(fields: &Map<String, Value>, key: &str) -> Option<f64> {
    let f = fields.get(key)?;
    if f.get("nullValue").is_some() {
        return None;
    }
    if let Some(d) = f.get("doubleValue").and_then(|x| x.as_f64()) {
        return Some(validation::round_kg(d));
    }
    read_fs_int(fields, key).map(|n| n as f64)
}

fn read_fs_str(fields: &Map<String, Value>, key: &str) -> Option<String> {
    fields
        .get(key)?
        .get("stringValue")?
        .as_str()
        .map(|s| s.to_string())
}

fn parse_fs_milling(doc: &Value) -> Option<MillingRecord> {
    let fields = doc.get("fields")?.as_object()?;
    let date = read_fs_str(fields, "date");
    let end_date = read_fs_str(fields, "endDate").or_else(|| date.clone());
    Some(MillingRecord {
        id: read_fs_int(fields, "id")?,
        date,
        end_date,
        variety: read_fs_str(fields, "variety"),
        paddy_kg: read_fs_opt_double(fields, "paddyKg"),
        paddy_bags: read_fs_int(fields, "paddyBags"),
        rice_kg: read_fs_opt_double(fields, "riceKg"),
        broken_kg: read_fs_opt_double(fields, "brokenKg"),
        husk_bags: read_fs_int(fields, "huskBags"),
        meter_start: read_fs_opt_double(fields, "meterStart"),
        meter_end: read_fs_opt_double(fields, "meterEnd"),
        service_done: fields
            .get("serviceDone")
            .and_then(|v| v.get("booleanValue"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    })
}

fn parse_fs_ledger(doc: &Value) -> Option<LedgerEntry> {
    let fields = doc.get("fields")?.as_object()?;
    let comm_s = read_fs_str(fields, "commodity")?;
    let kind_s = read_fs_str(fields, "kind")?;
    Some(LedgerEntry {
        id: read_fs_int(fields, "id")?,
        date: read_fs_str(fields, "date"),
        commodity: Commodity::from_db(&comm_s)?,
        delta_kg: read_fs_opt_double(fields, "deltaKg"),
        delta_bags: read_fs_int(fields, "deltaBags"),
        kind: LedgerKind::from_db(&kind_s)?,
        variety: read_fs_str(fields, "variety"),
        harvest_date: read_fs_str(fields, "harvestDate"),
        destination: read_fs_str(fields, "destination"),
        note: read_fs_str(fields, "note"),
        milling_id: read_fs_int(fields, "millingId"),
        donor_name: read_fs_str(fields, "donorName"),
        donor_phone: read_fs_str(fields, "donorPhone"),
        donor_address: read_fs_str(fields, "donorAddress"),
    })
}

fn save_auth_session(dir: &Path, session: &StoredAuthSession) {
    let _ = fs::create_dir_all(dir);
    if let Ok(raw) = serde_json::to_string_pretty(session) {
        let _ = fs::write(dir.join("auth.json"), raw);
    }
}

fn load_auth_session(dir: &Path) -> Option<StoredAuthSession> {
    let raw = fs::read_to_string(dir.join("auth.json")).ok()?;
    serde_json::from_str(&raw).ok()
}

fn clear_auth_session(dir: &Path) {
    let _ = fs::remove_file(dir.join("auth.json"));
}

pub fn apply_cloud_snapshot_if_changed(
    db: &mut crate::db::StoreDb,
    snapshot: &BackupSnapshot,
    remote_initialized: bool,
) -> Result<bool, String> {
    let current = db.export_snapshot()?;
    if !remote_initialized && snapshot.millings.is_empty() && snapshot.ledger_entries.is_empty() {
        return Ok(false);
    }
    if current.millings == snapshot.millings && current.ledger_entries == snapshot.ledger_entries {
        return Ok(false);
    }
    db.apply_cloud_stock_snapshot(snapshot)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_embedded_firebase_config_parses() {
        let cfg = serde_json::from_str::<SharedFirebaseConfig>(EMBEDDED_CONFIG_JSON).unwrap();
        assert!(!cfg.project_id.is_empty());
        assert!(!cfg.api_key.is_empty());

        let placeholder = serde_json::from_str::<SharedFirebaseConfig>(
            r#"{"project_id":"YOUR_FIREBASE_PROJECT_ID","api_key":"YOUR_KEY"}"#,
        )
        .unwrap();
        assert!(!placeholder.is_configured());
    }

    #[test]
    fn test_firestore_server_timestamp_write_format() {
        let mut fields = HashMap::new();
        fields.insert("updatedBy".to_string(), fs_str("editor@temple.org"));
        let map: Map<String, Value> = fields.into_iter().collect();
        let w = fs_write_with_server_time(
            "projects/p1/databases/(default)/documents/stores/main/stock/balances",
            map,
        );
        assert_eq!(
            w["updateTransforms"][0]["fieldPath"].as_str(),
            Some("updatedAt")
        );
        assert_eq!(
            w["updateTransforms"][0]["setToServerValue"].as_str(),
            Some("REQUEST_TIME")
        );
    }
}
