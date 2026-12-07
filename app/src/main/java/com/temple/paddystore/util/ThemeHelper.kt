package com.temple.paddystore.util

import android.app.Activity
import android.content.Context
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.util.TypedValue
import android.view.View
import android.view.WindowManager
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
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

    @Suppress("DEPRECATION")
    fun applySystemBars(activity: Activity) {
        val win = activity.window ?: return
        val pageColor = resolveColor(activity, R.attr.psBgPage)
        val headerColor = resolveColor(activity, R.attr.psBgHeader)
        val isAmoled = getTheme(activity) == THEME_AMOLED

        win.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS)
        win.clearFlags(
            WindowManager.LayoutParams.FLAG_TRANSLUCENT_STATUS or
                WindowManager.LayoutParams.FLAG_TRANSLUCENT_NAVIGATION
        )
        win.statusBarColor = headerColor
        win.navigationBarColor = pageColor
        if (Build.VERSION.SDK_INT >= 28) {
            win.navigationBarDividerColor = pageColor
        }
        if (Build.VERSION.SDK_INT >= 29) {
            win.isNavigationBarContrastEnforced = false
            win.isStatusBarContrastEnforced = false
        }
        win.setBackgroundDrawable(ColorDrawable(pageColor))
        win.decorView.setBackgroundColor(pageColor)

        val controller = WindowCompat.getInsetsController(win, win.decorView)
        controller.isAppearanceLightStatusBars = !isAmoled
        controller.isAppearanceLightNavigationBars = !isAmoled
    }

    fun setupEdgeToEdge(activity: Activity, rootView: View, headerView: View) {
        applySystemBars(activity)
        WindowCompat.setDecorFitsSystemWindows(activity.window, false)

        val baseHeaderTop = headerView.paddingTop
        val baseRootLeft = rootView.paddingLeft
        val baseRootRight = rootView.paddingRight
        val baseRootBottom = rootView.paddingBottom

        ViewCompat.setOnApplyWindowInsetsListener(rootView) { _, windowInsets ->
            val bars = windowInsets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val ime = windowInsets.getInsets(WindowInsetsCompat.Type.ime())
            headerView.setPadding(
                headerView.paddingLeft,
                baseHeaderTop + bars.top,
                headerView.paddingRight,
                headerView.paddingBottom
            )
            rootView.setPadding(
                baseRootLeft + bars.left,
                rootView.paddingTop,
                baseRootRight + bars.right,
                baseRootBottom + maxOf(bars.bottom, ime.bottom)
            )
            windowInsets
        }
        ViewCompat.requestApplyInsets(rootView)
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
