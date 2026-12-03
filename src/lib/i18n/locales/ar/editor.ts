// Player layout editor, its control and panel names, the cast overlay, image pickers in
// Settings, the TMDB key guide, and the player's capture and download messages.
const editor: Record<string, string> = {
  // Control, group, slot and state names (src/lib/player-chrome.ts)
  "HDR to SDR toggle": "تبديل HDR إلى SDR",
  "Window buttons (minimize, maximize, close)": "أزرار النافذة (تصغير، تكبير، إغلاق)",
  "Menus": "القوائم",
  "Above bar · right": "فوق الشريط · يمين",
  "Downloading": "جارٍ التنزيل",

  // Layout editor
  "Layout editor · {theme}": "محرر التخطيط · {theme}",
  "Enter fullscreen": "الدخول إلى ملء الشاشة",
  "Close editor": "إغلاق المحرر",
  "Show {name}": "إظهار {name}",
  "Together": "المشاهدة معًا",
  "Tight": "ضيّق",
  "Mid": "متوسط",
  "Wide": "عريض",
  "Slot is getting crowded ({count}/{limit}). May overflow on narrow screens.":
    "الخانة أصبحت مزدحمة ({count}/{limit}). قد تتجاوز حدود الشاشات الضيقة.",
  "You": "أنت",
  "this scene is wild": "هذا المشهد جنوني",
  "no way 😂": "مستحيل 😂",
  "didn't see that coming": "لم أتوقّع ذلك أبدًا",
  "Press T to chat...": "اضغط T للدردشة...",

  // Custom control icons
  "Icon locked": "الأيقونة مقفلة",
  "Please choose a PNG, SVG, JPG, or WebP image.": "يُرجى اختيار صورة PNG أو SVG أو JPG أو WebP.",
  "Icon must be under {max} KB. Yours is {size} KB.":
    "يجب أن يكون حجم الأيقونة أقل من {max} كيلوبايت. حجم أيقونتك {size} كيلوبايت.",
  "large file ({size} KB)": "ملف كبير ({size} كيلوبايت)",
  "tiny ({width}×{height}px)": "صغيرة جدًا ({width}×{height} بكسل)",
  "huge ({width}×{height}px)": "ضخمة ({width}×{height} بكسل)",
  "Could not read the file.": "تعذّرت قراءة الملف.",
  "Unexpected file contents.": "محتوى الملف غير متوقّع.",
  "Use this icon for all states": "استخدام هذه الأيقونة لكل الحالات",
  "{label} icon": "أيقونة {label}",
  "Reset icon": "إعادة تعيين الأيقونة",

  // Layout profiles
  "No profile": "لا يوجد ملف شخصي",
  "Save layout profile": "حفظ ملف شخصي للتخطيط",
  "Profile name": "اسم الملف الشخصي",
  "Rename profile": "إعادة تسمية الملف الشخصي",
  "Delete \"{name}\"? This can't be undone.": "هل تريد حذف \"{name}\"؟ لا يمكن التراجع عن هذا الإجراء.",
  "No saved profiles yet.": "لا توجد ملفات شخصية محفوظة بعد.",

  // Casting overlay
  "Connecting to": "جارٍ الاتصال بـ",
  "Paused on": "متوقّف مؤقتًا على",

  // Frame grab, GIF and clip capture
  "Screenshot saved to Pictures/Harbor": "تم حفظ لقطة الشاشة في مجلد Pictures/Harbor",
  "Screenshot saved to downloads": "تم حفظ لقطة الشاشة في مجلد التنزيلات",
  "Frame grab failed": "فشل التقاط الإطار",
  "GIF saved to Pictures/Harbor": "تم حفظ صورة GIF في مجلد Pictures/Harbor",
  "GIF saved to downloads": "تم حفظ صورة GIF في مجلد التنزيلات",
  "GIF export failed": "فشل تصدير صورة GIF",
  "Clip saved to Pictures/Harbor": "تم حفظ المقطع في مجلد Pictures/Harbor",
  "Clip saved to downloads": "تم حفظ المقطع في مجلد التنزيلات",
  "Clip save failed": "فشل حفظ المقطع",

  // Video download
  "Browser download failed": "فشل التنزيل عبر المتصفح",
  "Save dialog failed": "تعذّر فتح نافذة الحفظ",
  "Video": "فيديو",

  // Background and seek-bar image pickers
  "Couldn't save that background. Your local storage is full. Try a smaller crop or clear cached data.":
    "تعذّر حفظ هذه الخلفية. مساحة التخزين المحلية ممتلئة. جرّب اقتصاصًا أصغر أو امسح البيانات المخزّنة مؤقتًا.",
  "Couldn't compress this image small enough. Try a different photo or crop it down.":
    "تعذّر ضغط هذه الصورة إلى حجم صغير بما يكفي. جرّب صورة أخرى أو اقتصّها.",
  "Couldn't read that image. Try a different file.": "تعذّرت قراءة هذه الصورة. جرّب ملفًا آخر.",
  "Couldn't read that image. Try a PNG, JPEG, or WebP.": "تعذّرت قراءة هذه الصورة. جرّب صورة PNG أو JPEG أو WebP.",
  "That SVG is {size} (max 512 KB). Optimize it at svgomg or save it smaller and try again.":
    "حجم ملف SVG هذا {size} (الحد الأقصى 512 كيلوبايت). حسّنه عبر svgomg أو احفظه بحجم أصغر ثم حاول مرة أخرى.",
  "Animated GIFs are kept as-is to preserve animation, but this one is {size} and the cap is 2 MB. Try a shorter or lower-frame-rate version.":
    "تُحفظ صور GIF المتحركة كما هي للحفاظ على الحركة، لكن حجم هذه الصورة {size} والحد الأقصى 2 ميجابايت. جرّب نسخة أقصر أو بمعدل إطارات أقل.",
  "That file is {size}. Source images need to be under 16 MB before resizing.":
    "حجم هذا الملف {size}. يجب أن تكون الصورة الأصلية أقل من 16 ميجابايت قبل تغيير حجمها.",
  "Even after auto-shrinking this image is still too big to store. Try one with a tighter crop.":
    "حتى بعد التصغير التلقائي، لا تزال هذه الصورة أكبر من أن تُحفظ. جرّب صورة باقتصاص أضيق.",

  // TMDB key guide (TMDB's own pages are in English, so their button names stay in English)
  "Make a free TMDB account": "أنشئ حسابًا مجانيًا في TMDB",
  "Open themoviedb.org and sign up. It is completely free and takes a few seconds.":
    "افتح themoviedb.org وأنشئ حسابًا. التسجيل مجاني تمامًا ولا يستغرق سوى بضع ثوانٍ.",
  "Open the API settings": "افتح إعدادات API",
  "Profile picture, then Settings, then API in the left sidebar. Press Create and pick Developer.":
    "انقر صورة الملف الشخصي، ثم Settings، ثم API في الشريط الجانبي الأيسر. اضغط Create واختر Developer.",
  "Fill the form (the part everyone gets stuck on)": "املأ النموذج (الخطوة التي يتعثّر عندها الجميع)",
  "It asks for an Application URL plus a few details. None of it is ever checked. Put anything in the URL field and keep going.":
    "يطلب النموذج Application URL وبعض التفاصيل الأخرى، ولا يُتحقَّق من أيٍّ منها أبدًا. ضع أي شيء في حقل الرابط وتابع.",
  "For Application URL, type any address at all, like https://harbor.app or http://localhost. TMDB never visits it. The only thing you actually need is the API key.":
    "في حقل Application URL، اكتب أي عنوان على الإطلاق، مثل https://harbor.app أو http://localhost. لن تزوره TMDB أبدًا. كل ما تحتاجه فعلًا هو مفتاح الـ API.",
  "Copy your API Key (v3 auth)": "انسخ مفتاح API Key (v3 auth)",
  "After you submit, copy the value labelled API Key (v3 auth). It is the short one, not the long Read Access Token.":
    "بعد الإرسال، انسخ القيمة المعنونة API Key (v3 auth). إنها القيمة القصيرة، وليست Read Access Token الطويلة.",
  "Paste it into Harbor": "الصقه في Harbor",
  "Drop it in the TMDB field right here. Harbor saves it on its own and the whole app lights up.":
    "ضعه في حقل TMDB هنا. يحفظه Harbor تلقائيًا فتعمل ميزات التطبيق كلها.",
};

export default editor;
