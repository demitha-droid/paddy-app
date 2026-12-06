package com.temple.paddystore.util

import android.content.Context
import android.content.res.Configuration
import android.os.LocaleList
import com.temple.paddystore.model.WeightUnit
import java.util.Locale

/**
 * Persists the user's English/Sinhala UI preference and weight display/input unit (kg vs tons),
 * and wraps Activity base contexts without requiring external libraries.
 */
object LocaleHelper {
    private const val PREFS_NAME = "paddy_store_prefs"
    private const val KEY_LANGUAGE = "app_lang"
    private const val KEY_WEIGHT_UNIT = "weight_unit"
    const val LANG_EN = "en"
    const val LANG_SI = "si"

    fun getLanguage(context: Context): String {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return when (prefs.getString(KEY_LANGUAGE, LANG_EN)) {
            LANG_SI -> LANG_SI
            else -> LANG_EN
        }
    }

    fun setLanguage(context: Context, lang: String) {
        val clean = if (lang == LANG_SI) LANG_SI else LANG_EN
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_LANGUAGE, clean)
            .apply()
    }

    fun toggleLanguage(context: Context): String {
        val next = if (getLanguage(context) == LANG_SI) LANG_EN else LANG_SI
        setLanguage(context, next)
        return next
    }

    fun getWeightUnit(context: Context): WeightUnit {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return WeightUnit.fromPref(prefs.getString(KEY_WEIGHT_UNIT, WeightUnit.KG.prefValue))
    }

    fun setWeightUnit(context: Context, unit: WeightUnit) {
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_WEIGHT_UNIT, unit.prefValue)
            .apply()
    }

    fun getAppLocale(context: Context): Locale {
        return if (getLanguage(context) == LANG_SI) Locale("si", "LK") else Locale.US
    }

    fun wrap(context: Context): Context {
        val lang = getLanguage(context)
        val locale = if (lang == LANG_SI) Locale("si", "LK") else Locale.ENGLISH
        val config = Configuration(context.resources.configuration)
        config.setLocale(locale)
        config.setLocales(LocaleList(locale))
        return context.createConfigurationContext(config)
    }
}
