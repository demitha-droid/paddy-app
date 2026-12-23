package com.temple.paddystore.ui

import android.view.View

/**
 * Navigation tabs for the 11 app sections. App always opens on DASHBOARD.
 */
enum class Section {
    DASHBOARD,
    DAILY_UPDATES,
    RICE_NEEDS,
    PADDY,
    RICE,
    BROKEN,
    HUSK,
    MILLING,
    SUMMARY,
    HISTORY,
    REPORT,
    METER_READING,
    BACKUP,
    SETTINGS
}

/**
 * Lightweight controller for each section view hosted in MainActivity.
 */
interface SectionController {
    val rootView: View
    fun refresh()
}
