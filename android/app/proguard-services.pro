# The custom ROM's Zorya Services AIDL contract and its client, for the
# GitHub and F-Droid builds, which look for that separate app. The Play build
# doesn't (BuildConfig.SERVICES_ADDON), so R8 drops the client there
# (android/scripts/check-store-build.py checks it's gone).
-keep class app.zorya.services.** { *; }
