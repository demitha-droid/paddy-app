# Paddy Store (`v1.16`)

A bilingual (English / සිංහල) temple paddy and rice store stock-keeping ledger for **Android** (Kotlin + SQLite), **Windows (Rust)** (native `eframe`/`egui` + bundled SQLite), and **Windows (C++20)** (native Win32 + Direct2D + DirectWrite + bundled SQLite3) with instant **View-Only Mode**, **Cloud Firestore** live sync, offline persistence, and **Editor Login** for authorized devices.

## Downloads (`v1.16`)

| Platform | Download | Details |
| --- | --- | --- |
| **Android App** | **[Download PaddyStore-signed.apk](https://github.com/demitha-droid/paddy-app/raw/main/release/PaddyStore-signed.apk)** | Android 8.0+ (Min SDK 26 / Target SDK 34) · Signed APK · `2.42 MB` (`2,539,070 bytes`) |
| **Windows Installer (Rust)** | **[Download PaddyStore-Setup.exe](https://github.com/demitha-droid/paddy-app/raw/main/release/PaddyStore-Setup.exe)** | Windows 10/11 64-bit · Standalone Rust installer & uninstaller · `6.91 MB` (`7,243,264 bytes`) |
| **Windows App (C++20)** | **[Download PaddyStoreCpp.exe](https://github.com/demitha-droid/paddy-app/raw/main/release/PaddyStoreCpp.exe)** | Windows 10/11 64-bit · Standalone C++20 / Direct2D app · `6.77 MB` (`7,103,208 bytes`) |
| **Windows Setup (C++20)** | **[Download PaddyStoreCppSetup.exe](https://github.com/demitha-droid/paddy-app/raw/main/release/PaddyStoreCppSetup.exe)** | Windows 10/11 64-bit · Installs `PaddyStoreCpp.exe` (keep both in same folder) · `3.57 MB` (`3,748,012 bytes`) |

> **Note:** Both Windows versions (Rust and C++) run side-by-side with separate local data folders (`%LOCALAPPDATA%\PaddyStore\` vs `%LOCALAPPDATA%\PaddyStoreCpp\`). All builds open straight into the live dashboard in **View-Only Mode** with no registration or login required. Authorized editors can unlock adding, editing, milling, and deleting via **Login** (verified against `editors/{uid}` in Cloud Firestore).

- **Live Sync & Offline Support**: Uses shared config ([`firebase-config.example.json`](firebase-config.example.json) -> local gitignored `firebase-config.json`) and [`firestore.rules`](firestore.rules) with Firestore offline cache + SQLite storage.
- **Themes**: Switch between **Warm Ceremonial (Default)**, **Light**, and **True AMOLED (`#000000`)**.
- **Privacy**: No analytics, no ads, `android:allowBackup="false"`, and only authorized editors can write to `stores/main/`.

---

## Screens & Navigation

The app opens directly on the **Home Dashboard** under a **Shadvarna Ceremonial** theme (soft ivory top bar with a calm warm hairline divider, warm temple sandstone canvas, a **2x2 color-coded stock bento grid** for Paddy, Rice, Rice Dust, and Husk, an expanded **Recent History** feed, a **15,000 kg machine service meter**, and oversized big-thumb controls). The clean top bar displays a serene three-petal Shadvarna lotus motif beside the live active screen title (**Store Overview**, **Paddy**, **Rice**, etc.) and current date, paired on the right with a quick **Settings** gear button directly before the gold-outlined **English / සිංහල** pill switcher. A **floating charcoal bottom capsule** (**Home**, **Milling**, **More**) with vector icons opens all 11 sections cleanly, and pressing Back on any other tab returns to **Home** instead of closing the app:

0. **Home Dashboard**
   - Shows all 4 live store stocks together (**Paddy**, **Rice**, **Rice Dust**, **Husk**) in Shadvarna-bordered tiles with quick **Correct** stock dialogs and tap-through navigation.
   - Displays an expanded **Recent History** feed (up to the 30 latest entries in a compact scrollable list) between the stock widgets and the service meter, stretching dynamically to fill the Home viewport cleanly down to the bottom bar.
   - Displays the **Machine Service Meter** (`X / 15,000 kg`) with a color-changing progress bar (`Gold` normal -> `Orange` approaching at 85% -> `Crimson` alert when `>= 15,000 kg`) and quick **+ Paddy In** / **+ New Milling** buttons.

1. **Paddy**
   - Displays current **Paddy Stock** in `kg` and `bags` with a **Correct Stock** control, and a separate **Rice Stock** box directly below it in `kg` with its own **Correct Stock** control.
   - **Paddy In** form: date brought in (default today, editable), harvest date (default today, editable), paddy variety (autocomplete from previously used varieties), weight (`kg`), number of bags, optional **Donor Information** (donor name with autocomplete, phone number, and address), and an optional note.
   - **Correct Stock** control: enter physically counted `kg` and `bags` to record a `CORRECTION` adjustment by the difference.
   - Recent Paddy entries list below (tap a milling entry to view milling details; long-press an entry to delete).

2. **Rice**
   - Displays current **Rice Stock** (`kg`).
   - **Rice In (Offering)** form: date, weight (`kg`), optional bags, and optional note.
   - **Rice Out** form: date, required destination (with autocomplete), and weight (`kg`), with a live indicator showing `Rice left after this: X kg` (or insufficient stock warning).
   - **Correct Stock** control and recent Rice entries list.

3. **Rice Dust**
   - Displays current **Rice Dust Stock** (`kg`).
   - **Rice Dust Out** form (date, required destination, weight `kg`), **Correct Stock**, and recent entries list.

4. **Husk**
   - Displays current **Husk Stock** in `bags`.
   - **Husk Out** form (date, required destination, bags), **Correct Stock**, and recent entries list.

5. **Milling**
   - Displays `"Milled since last machine service: X kg (Y tons)"` and current available Paddy stock.
   - **New Milling** form: date, paddy taken out (`kg` and `bags`), rice produced (`kg`), rice dust (`kg`), husk (`bags`), and **"Machine serviced at this milling"** checkbox (resets the service counter after saving).
   - List of past millings below; tapping any milling opens **Milling Details** (`MillingDetailActivity`, non-exported) showing inputs, outputs, head rice recovery %, and total milled since the last service.

6. **Summary**
   - **Monthly / Yearly** toggle with previous/next (`◀` / `▶`) period navigation.
   - Shows totals for Paddy In, Rice In (Offering), Rice Out, Rice Dust (produced & out), Husk Out, Milling totals, plus all current store stock and the machine service counter.

7. **History**
   - Unified chronological feed across all sections (newest first, paginated), rendered as one readable line per entry (each milling is combined into a single entry).
   - Tap a milling to open **Milling Details**; tap a regular entry to inspect full fields; long-press any entry to delete it (with confirmation and negative-stock protection).

8. **Report**
   - Generates a plain-text report for the current month and current year plus current store stock in the selected language.
   - **Download Report**: saves a `.txt` file using Android's system file picker (no storage permissions required).
   - **Send on WhatsApp**: opens WhatsApp / WhatsApp Business directly if installed, falling back to the generic Android share chooser.

9. **Backup**
   - Displays `"Last auto backup: <time>"` and the private local auto-backup location.
   - **Save Backup** & **Share Backup**: exports the complete database as a verified `.json` file.
   - **Restore Backup**: lets you pick a `.json` backup file and validates the entire file before replacing data in a single transaction.

10. **Settings**
    - **Language**: switch instantaneously between **English** and **සිංහල** (Sinhala).
    - **Theme**: switch between **Default** (warm Shadvarna Ceremonial), **Light** (crisp Daylight), and **Dark AMOLED** (true pitch-black `#000000`), keeping **Default** active on fresh install.
    - **Reset App Data**: **Clear All Data (Reset)** option protected by two consecutive confirmation warnings before deleting all stock, milling, and history records.

---

## Data Model

All stock state is stored in SQLite (`paddy_store.db`, version 2) using two tables and bound-parameter queries:

### `ledger` table (single source of truth)
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | Row ID |
| `date` | `TEXT NOT NULL` | `yyyy-MM-dd` |
| `commodity` | `TEXT NOT NULL` | `PADDY`, `RICE`, `BROKEN` (Rice Dust), or `HUSK` |
| `delta_kg` | `REAL NOT NULL DEFAULT 0` | Positive for additions, negative for deductions |
| `delta_bags` | `INTEGER NOT NULL DEFAULT 0` | Bag delta |
| `kind` | `TEXT NOT NULL` | `PADDY_IN`, `RICE_IN`, `RICE_OUT`, `BROKEN_OUT`, `HUSK_OUT`, `MILLING_PADDY_OUT`, `MILLING_RICE_IN`, `MILLING_BROKEN_IN`, `MILLING_HUSK_IN`, `CORRECTION` |
| `variety` | `TEXT` | Paddy variety (`PADDY_IN`) |
| `harvest_date` | `TEXT` | Harvest date (`PADDY_IN`) |
| `destination` | `TEXT` | Issue destination (`*_OUT`) |
| `note` | `TEXT` | Optional offering/correction note |
| `milling_id` | `INTEGER REFERENCES milling(id)` | Links the 4 rows of a milling |
| `donor_name` | `TEXT` | Optional donor name (`PADDY_IN`) |
| `donor_phone` | `TEXT` | Optional donor phone number (`PADDY_IN`) |
| `donor_address` | `TEXT` | Optional donor address (`PADDY_IN`) |

Indexes are created on `ledger(date)`, `ledger(commodity)`, `ledger(milling_id)`, and `milling(date)`.

### `milling` table
| Column | Type | Notes |
| --- | --- | --- |
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | Milling ID |
| `date` | `TEXT NOT NULL` | `yyyy-MM-dd` |
| `paddy_kg` | `REAL NOT NULL` | Paddy taken out (kg) |
| `paddy_bags` | `INTEGER NOT NULL` | Paddy taken out (bags) |
| `rice_kg` | `REAL NOT NULL` | Head rice produced (kg) |
| `broken_kg` | `REAL NOT NULL` | Rice dust produced (kg) |
| `husk_bags` | `INTEGER NOT NULL` | Husk produced (bags) |
| `service_done` | `INTEGER NOT NULL DEFAULT 0` | `1` if machine serviced at this milling |

- **Stock totals** are never stored as mutable counters; they are always computed in a single aggregate SQL query (`SUM(delta_kg)` and `SUM(delta_bags)` grouped by `commodity`).
- **Milling saves** execute in one database transaction: inserting 1 `milling` row and its 4 `ledger` rows (`MILLING_PADDY_OUT`, `MILLING_RICE_IN`, `MILLING_BROKEN_IN`, `MILLING_HUSK_IN`) sharing `milling_id`.
- **Negative-stock protection**: out entries, millings, and deletions that would reduce any commodity stock below zero are refused before committing.

---

## Backup & Restore

- **JSON Format & Tamper Detection**: Every backup JSON includes `app` (`"PaddyStore"`), `version` (`2`, with backward-compatible restore for `version` `1`), `exported_at`, a deterministic `checksum_sha256` computed over all `milling` and `ledger` rows, and the full `milling` and `ledger` arrays.
- **Automatic Local Backup**: After every data change (add, milling, correction, delete, or restore), the app silently writes an atomic backup (`write .tmp -> rename`) to its private external files folder (`<app-external-files>/auto-backup/paddy-store-auto-backup.json`) without requesting any storage permissions, and displays `Last auto backup: <time>` on the Backup screen.
- **Validation Before Restore**: Before opening a write transaction, restore verifies JSON structure, app identifier, format version, SHA-256 checksum, strict `yyyy-MM-dd` dates, numeric bounds (`0..1,000,000 kg`, `0..100,000 bags`), valid commodity/kind pairing, 1-to-4 milling-to-ledger consistency, and non-negative final stock totals. Invalid or tampered files are refused with existing data untouched.
- **Atomic Application**: Validated backups replace existing rows inside a single SQLite transaction.

---

## Building & Signing

- **Debug APK & Unit Tests**:
  ```powershell
  .\gradlew.bat testDebugUnitTest assembleDebug
  ```
- **Signed Release APK**:
  Configure signing via `keystore.properties` (excluded from Git) or environment variables `PADDY_STORE_FILE`, `PADDY_STORE_PASSWORD`, `PADDY_KEY_ALIAS`, and `PADDY_KEY_PASSWORD`, then run:
  ```powershell
  .\gradlew.bat assembleRelease
  ```
  Pre-built signed release APK: `release/PaddyStore-signed.apk` (also `app/build/outputs/apk/release/app-release.apk`).
  Always reuse the same keystore and increment `versionCode` in `app/build.gradle.kts` so future APK updates install over the existing app without uninstalling.
- **Windows Rust App & Standalone Installer**:
  ```powershell
  cd windows
  cargo test --offline
  cargo build --release --offline
  cd installer
  cargo test --offline --target-dir ..\target
  cargo build --release --offline --target-dir ..\target
  ```
  Pre-built Windows standalone installer: `release/PaddyStore-Setup.exe`.
- **Windows C++20 App & Setup Utility (`windows-cpp/`):**
  ```powershell
  cmake -S windows-cpp -B windows-cpp/build -G Ninja -DCMAKE_BUILD_TYPE=Release
  cmake --build windows-cpp/build
  ctest --test-dir windows-cpp/build --output-on-failure
  ```
  Pre-built C++20 binaries: `release/PaddyStoreCpp.exe` and `release/PaddyStoreCppSetup.exe` (uses `firebase-config.json` embedded at build time via `build/generated/`, falling back to `firebase-config.example.json` or a side-by-side `firebase-config.json` beside the `.exe`).
- **Firebase Configuration**:
  Copy `firebase-config.example.json` to `firebase-config.json` (gitignored) and populate your Firebase project credentials before building releases.
