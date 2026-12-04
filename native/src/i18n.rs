//! English and Arabic texts. Arabic also flips the layout to right-to-left.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    En,
    Ar,
}

impl Lang {
    pub fn rtl(self) -> bool {
        self == Lang::Ar
    }
}

/// The text for `key` in `lang`. A key without a translation shows itself, so a missing one
/// is easy to spot.
pub fn t(lang: Lang, key: &'static str) -> &'static str {
    let pair: Option<(&str, &str)> = match key {
        "app.name" => Some(("Harbor", "هاربر")),
        "nav.home" => Some(("Home", "الرئيسية")),
        "nav.search" => Some(("Search", "بحث")),
        "nav.addons" => Some(("Addons", "الإضافات")),
        "nav.settings" => Some(("Settings", "الإعدادات")),
        "common.loading" => Some(("Loading…", "جارٍ التحميل…")),
        "common.retry" => Some(("Retry", "إعادة المحاولة")),
        "common.back" => Some(("Back", "رجوع")),
        "common.error" => Some(("Something went wrong", "حدث خطأ")),
        "home.continue" => Some(("Continue watching", "تابع المشاهدة")),
        "home.empty" => Some((
            "No catalogs yet. Add an addon or sign in to Stremio in Settings.",
            "لا توجد قوائم بعد. أضف إضافة أو سجّل الدخول إلى Stremio من الإعدادات.",
        )),
        "kind.movie" => Some(("Movies", "أفلام")),
        "kind.series" => Some(("Series", "مسلسلات")),
        "search.placeholder" => Some(("Search movies and series…", "ابحث عن أفلام ومسلسلات…")),
        "search.none" => Some(("Nothing found.", "لا توجد نتائج.")),
        "search.hint" => Some(("Type a title and press Enter.", "اكتب اسم عمل ثم اضغط Enter.")),
        "detail.play" => Some(("Play", "تشغيل")),
        "detail.resume" => Some(("Resume", "استئناف")),
        "detail.season" => Some(("Season", "الموسم")),
        "detail.specials" => Some(("Specials", "حلقات خاصة")),
        "detail.episode" => Some(("Episode", "الحلقة")),
        "detail.cast" => Some(("Cast", "طاقم العمل")),
        "detail.director" => Some(("Director", "المخرج")),
        "streams.title" => Some(("Sources", "المصادر")),
        "streams.loading" => Some(("Asking your addons…", "جارٍ سؤال الإضافات…")),
        "streams.none" => Some((
            "No source found. Stream addons (for example Torrentio) come from your Stremio account or Addons.",
            "لم يُعثر على مصدر. إضافات المصادر (مثل Torrentio) تأتي من حساب Stremio أو من صفحة الإضافات.",
        )),
        "streams.best" => Some(("Best pick", "الأفضل")),
        "streams.failed" => Some(("did not answer", "لم تستجب")),
        "streams.torrent" => Some((
            "Torrent sources play through Harbor's built-in engine; the first seconds can take a while.",
            "مصادر التورنت تعمل عبر محرك هاربر المدمج؛ قد تتأخر الثواني الأولى قليلاً.",
        )),
        "torrent.connecting" => Some(("Connecting to peers…", "جارٍ الاتصال بالأقران…")),
        "player.opening" => Some(("Opening the player…", "جارٍ فتح المشغّل…")),
        "player.failed" => Some(("The player could not start", "تعذّر تشغيل المشغّل")),
        "player.external" => Some(("Opens in your browser", "يفتح في المتصفح")),
        "addons.installed" => Some(("Installed addons", "الإضافات المثبتة")),
        "addons.add" => Some(("Add", "إضافة")),
        "addons.url" => Some(("Addon URL (…/manifest.json)", "رابط الإضافة (…/manifest.json)")),
        "addons.remove" => Some(("Remove", "إزالة")),
        "addons.fromAccount" => Some((
            "Your Stremio account's addons are used while you are signed in.",
            "تُستخدم إضافات حسابك في Stremio ما دمت مسجّل الدخول.",
        )),
        "settings.language" => Some(("Language", "اللغة")),
        "settings.account" => Some(("Stremio account", "حساب Stremio")),
        "settings.email" => Some(("Email", "البريد الإلكتروني")),
        "settings.password" => Some(("Password", "كلمة المرور")),
        "settings.signIn" => Some(("Sign in", "تسجيل الدخول")),
        "settings.signOut" => Some(("Sign out", "تسجيل الخروج")),
        "settings.signedIn" => Some(("Signed in as", "مسجّل الدخول باسم")),
        "settings.syncAddons" => Some(("Refresh addons from account", "تحديث الإضافات من الحساب")),
        "settings.about" => Some((
            "Harbor native preview: the Windows app rewritten in Rust.",
            "نسخة هاربر الأصلية التجريبية: تطبيق ويندوز مكتوب بلغة Rust.",
        )),
        _ => None,
    };
    match pair {
        Some((en, ar)) => match lang {
            Lang::En => en,
            Lang::Ar => ar,
        },
        None => key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_used_in_the_code_has_both_languages() {
        let src = [
            include_str!("app.rs"),
            include_str!("ui.rs"),
        ]
        .concat();
        let mut missing = Vec::new();
        let mut rest = src.as_str();
        while let Some(i) = rest.find("t(\"") {
            rest = &rest[i + 3..];
            let Some(end) = rest.find('"') else { break };
            let key = &rest[..end];
            if key.contains('.') && t(Lang::En, Box::leak(key.to_string().into_boxed_str())) == key {
                missing.push(key.to_string());
            }
        }
        assert!(missing.is_empty(), "keys without text: {missing:?}");
    }
}
