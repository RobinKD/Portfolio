# The page calls these methods by their name.
-keepclassmembers class io.github.robinkd.portfolio.MainActivity$* {
    @android.webkit.JavascriptInterface public <methods>;
}
# Rust finds this class and its methods by their names.
-keep class io.github.robinkd.portfolio.AlertCheck {
    native <methods>;
}
