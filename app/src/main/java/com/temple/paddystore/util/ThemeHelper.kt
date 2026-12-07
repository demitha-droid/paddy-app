package com.temple.paddystore.util

import android.app.Activity
import android.content.Context
import android.util.TypedValue
import androidx.core.content.ContextCompat
import com.temple.paddystore.R

/**
 * Persists and applies the user's selected app theme:
 * - "default": Shadvarna Ceremonial (warm ivory & temple sandstone) [default]
 * - "light": Crisp Daylight Light
 * - "amoled": True pitch-black (#000000) Dark AMOLED
 */
object ThemeHelper {
    private const val PREFS_NAME = "paddy_store_prefs"
    private const val KEY_THEME = "app_theme"

    const val THEME_DEFAULT = "default"
    const val THEME_LIGHT = "light"
    const val THEME_AMOLED = "amoled"

    fun getTheme(context: Context): String {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return when (prefs.getString(KEY_THEME, THEME_DEFAULT)) {
            THEME_LIGHT -> THEME_LIGHT
            THEME_AMOLED -> THEME_AMOLED
            else -> THEME_DEFAULT
        }
    }

    fun setTheme(context: Context, theme: String) {
        val clean = when (theme) {
            THEME_LIGHT -> THEME_LIGHT
            THEME_AMOLED -> THEME_AMOLED
            else -> THEME_DEFAULT
        }
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_THEME, clean)
            .apply()
    }

    fun getThemeResId(context: Context): Int {
        return when (getTheme(context)) {
            THEME_LIGHT -> R.style.Theme_PaddyStore_Light
            THEME_AMOLED -> R.style.Theme_PaddyStore_Amoled
            else -> R.style.Theme_PaddyStore
        }
    }

    fun apply(activity: Activity) {
        activity.setTheme(getThemeResId(activity))
    }

    fun resolveColor(context: Context, attrRes: Int): Int {
        val tv = TypedValue()
        if (!context.theme.resolveAttribute(attrRes, tv, true)) return 0
        return when {
            tv.type >= TypedValue.TYPE_FIRST_COLOR_INT && tv.type <= TypedValue.TYPE_LAST_COLOR_INT -> tv.data
            tv.resourceId != 0 -> ContextCompat.getColor(context, tv.resourceId)
            else -> tv.data
        }
    }
}
