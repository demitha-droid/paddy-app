import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val keystorePropsFile = rootProject.file("keystore.properties")
val keystoreProps = Properties()
if (keystorePropsFile.exists()) {
    keystorePropsFile.inputStream().use { keystoreProps.load(it) }
}

fun signingProp(propName: String, envName: String): String? {
    val cli = providers.gradleProperty(propName).orNull
    if (!cli.isNullOrBlank()) return cli
    val env = System.getenv(envName)
    if (!env.isNullOrBlank()) return env
    return keystoreProps.getProperty(propName)?.takeIf { it.isNotBlank() }
}

android {
    namespace = "com.temple.paddystore"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.temple.paddystore"
        minSdk = 26
        targetSdk = 34
        versionCode = 17
        versionName = "1.16"
    }

    val storePath = signingProp("PADDY_STORE_FILE", "PADDY_STORE_FILE")
    val storePasswordValue = signingProp("PADDY_STORE_PASSWORD", "PADDY_STORE_PASSWORD")
    val keyAliasValue = signingProp("PADDY_KEY_ALIAS", "PADDY_KEY_ALIAS")
    val keyPasswordValue = signingProp("PADDY_KEY_PASSWORD", "PADDY_KEY_PASSWORD")

    signingConfigs {
        if (storePath != null && storePasswordValue != null && keyAliasValue != null && keyPasswordValue != null) {
            create("release") {
                storeFile = rootProject.file(storePath)
                storePassword = storePasswordValue
                keyAlias = keyAliasValue
                keyPassword = keyPasswordValue
                enableV1Signing = true
                enableV2Signing = true
                enableV3Signing = true
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            val releaseSigning = signingConfigs.findByName("release")
            if (releaseSigning != null) {
                signingConfig = releaseSigning
            }
        }
        debug {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    testOptions {
        unitTests {
            isIncludeAndroidResources = true
            all {
                val localSdk34 = file(
                    "${System.getProperty("user.home")}/.m2/repository/org/robolectric/android-all-instrumented/14-robolectric-10818077-i7"
                )
                if (localSdk34.exists()) {
                    it.systemProperty("robolectric.offline", "true")
                    it.systemProperty("robolectric.dependency.dir", localSdk34.absolutePath)
                }
                it.testLogging {
                    events("passed", "skipped", "failed")
                    showStandardStreams = true
                }
            }
        }
    }

    sourceSets {
        getByName("main").assets.srcDir(layout.buildDirectory.dir("generated/sharedAssets"))
    }

    packaging {
        resources {
            excludes += listOf(
                "META-INF/*.kotlin_module",
                "META-INF/LICENSE*",
                "META-INF/NOTICE*",
                "kotlin/**",
                "DebugProbesKt.bin"
            )
        }
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0") {
        exclude(group = "androidx.profileinstaller", module = "profileinstaller")
    }
    implementation("androidx.recyclerview:recyclerview:1.3.0")
    implementation(platform("com.google.firebase:firebase-bom:33.7.0"))
    implementation("com.google.firebase:firebase-auth")
    implementation("com.google.firebase:firebase-firestore")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
    testImplementation("org.robolectric:robolectric:4.14.1")
    testImplementation("androidx.test:core:1.6.1")
}

val sharedFirebaseConfigSrc = rootProject.file("firebase-config.json").let {
    if (it.exists()) it else rootProject.file("firebase-config.example.json")
}

val syncSharedFirebaseConfig by tasks.registering(Copy::class) {
    from(sharedFirebaseConfigSrc)
    into(layout.buildDirectory.dir("generated/sharedAssets"))
    rename { "firebase-config.json" }
}

tasks.configureEach {
    if (name.startsWith("merge") && name.endsWith("Assets") || name == "preBuild") {
        dependsOn(syncSharedFirebaseConfig)
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}
