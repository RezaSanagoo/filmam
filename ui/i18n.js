"use strict";
// UI language. Persian text is the key; English is looked up here. Loaded after prefs.js.

const LANG = loadPrefs().lang === "en" ? "en" : "fa";

const EN = {
  // sizes and time
  "بایت": "B", "کیلوبایت": "KB", "مگابایت": "MB", "گیگابایت": "GB", "ترابایت": "TB",
  "ساعت": "h", "و": "", "دقیقه": "min", "ثانیه": "s",
  // general
  "بله": "Yes", "انصراف": "Cancel", "فیلم": "Movie", "سریال": "Series", "فایل": "files",
  "عنوان بدون اطلاعات": "titles without data on", "هنوز پوشه‌ای اضافه نشده است": "No folders added yet",
  "دوبله": "Dubbed", "زیرنویس": "Subtitles", "پخش": "Play", "فصل": "Season", "قسمت": "Episode",
  "مانده": "left", "بخش مخفی": "Hidden section", "خانه": "Home", "فیلم‌ها": "Movies", "سریال‌ها": "Series",
  "علاقه‌مندی‌ها": "Favorites", "ادامهٔ تماشا": "Continue watching", "پوشه‌ها": "Folders",
  "تنظیمات و ظاهر": "Settings & appearance", "نتایج جستجو": "Search results", "مدیریت": "Manage",
  "کتابخانهٔ فیلم": "Movie library", "جستجوی نام، سال یا ژانر…": "Search name, year or genre…",
  "اسکن دوبارهٔ پوشه‌ها": "Rescan folders", "دریافت اطلاعات از IMDb": "Getting data from IMDb", "توقف": "Stop",
  // home
  "به فیلمام خوش آمدید": "Welcome to Filmam",
  "پوشه‌هایی را که فیلم و سریال‌هایتان در آن‌ها است اضافه کنید. فیلمام فایل‌ها را پیدا می‌کند، نام و فصل و قسمت را تشخیص می‌دهد و پوستر، امتیاز و خلاصهٔ داستان را از IMDb می‌گیرد.":
    "Add the folders that hold your movies and series. Filmam finds the files, works out names, seasons and episodes, and gets posters, ratings and plots from IMDb.",
  "افزودن پوشه": "Add folder", "رأی": "votes", "ادامه از": "Resume from", "پخش فصل": "Play season",
  "سریال پیشنهادی": "Suggested series", "فیلم پیشنهادی": "Suggested movie", "نام فایل:": "File name:",
  "پخش با پخش‌کنندهٔ پیش‌فرض ویندوز": "Play with the Windows default player", "پخش با برنامهٔ سیستم": "Play in system player",
  "علاقه‌مندی": "Favorite", "ویرایش و تطبیق": "Edit and match", "جزئیات": "Details", "پیشنهاد دیگر": "Another suggestion",
  "سازنده": "Creator", "کارگردان": "Director", "بازیگران": "Cast", "همه": "All",
  "تازه‌های کتابخانه": "Recently added", "بهترین امتیازها در IMDb": "Top rated on IMDb", "هنوز ندیده‌اید": "Not watched yet",
  "فیلم‌های دوبله": "Dubbed movies",
  // grid
  "دیده‌نشده": "Unwatched", "1080p به بالا": "1080p and up", "بدون اطلاعات": "No data",
  "بخش مخفی خالی است": "The hidden section is empty",
  "در صفحهٔ هر فیلم یا سریال، از دکمهٔ ویرایش گزینهٔ «انتقال به بخش مخفی» را بزنید.": "On a title's page, use the edit button and choose \"Move to hidden section\".",
  "تازه‌ها": "Newest", "امتیاز": "Rating", "سال": "Year", "نام": "Name", "اخیراً دیده": "Recently watched",
  "همهٔ ژانرها": "All genres", "عنوان": "titles", "چیزی پیدا نشد": "Nothing found", "فیلترها یا جستجو را تغییر دهید.": "Change the filters or the search.",
  "چیزی برای ادامه نیست": "Nothing to continue",
  "فیلم‌ها و قسمت‌هایی که در پخش‌کنندهٔ داخلی نیمه‌کاره رها کنید، اینجا می‌آیند.": "Movies and episodes you stop halfway in the built-in player show up here.",
  // detail
  "قسمت‌ها": "Episodes", "از": "of", "دیده شده": "watched", "نسخه‌ها": "Versions", "بازگشت": "Back",
  "اطلاعات این عنوان در IMDb پیدا نشد.": "This title was not found on IMDb.",
  "نام انگلیسی را جستجو کنید یا لینک IMDb آن را بچسبانید.": "Search for its English name or paste its IMDb link.",
  "تطبیق با": "Match with", "زیرنویس چسبیده": "Hardsub", "فایل زیرنویس": "Subtitle file", "تا": "to",
  "علامت ندیده": "Mark unwatched", "علامت دیده‌شده": "Mark watched", "نمایش در پوشه": "Show in folder", "ویرایش": "Edit",
  "تطبیق دستی با IMDb (اگر اطلاعات اشتباه است)": "Match with IMDb by hand (if the data is wrong)",
  "دریافت دوبارهٔ اطلاعات و پوستر": "Fetch data and poster again", "انتخاب پوستر از روی کامپیوتر": "Pick a poster from this computer",
  "باز کردن صفحه": "Open page", "خارج کردن از بخش مخفی": "Remove from hidden section", "انتقال به بخش مخفی (با رمز)": "Move to hidden section (password)",
  "علامت همه به‌عنوان": "Mark all as", "ندیده": "unwatched", "دیده‌شده": "watched", "نام (برای جستجو)": "Name (for searching)",
  "نوع": "Type", "حذف اطلاعات IMDb این عنوان": "Remove this title's IMDb data", "ذخیره": "Save", "بستن": "Close",
  "در حال دریافت…": "Fetching…", "به‌روز شد": "Updated", "تصویر": "Image", "از بخش مخفی خارج شد": "Removed from the hidden section",
  "به بخش مخفی منتقل شد": "Moved to the hidden section", "اطلاعات و پوستر این عنوان پاک شود؟": "Remove this title's data and poster?",
  "تطبیق": "Match", "با": "with", "نام انگلیسی یا لینک": "English name or link", "جستجو": "Search",
  "نام انگلیسی فیلم را بنویسید یا لینک صفحهٔ آن در IMDb را بچسبانید. سپس روی پوستر درست کلیک کنید.": "Type the English name or paste the IMDb link, then click the right poster.",
  "در حال جستجو…": "Searching…", "نتیجه‌ای نبود. نام را کوتاه‌تر یا انگلیسی بنویسید.": "No results. Try a shorter or English name.",
  "سایر": "Other", "در حال دریافت اطلاعات": "Fetching data for", "اطلاعات": "Data for", "ذخیره شد": "Saved",
  // folders
  "تشخیص خودکار": "Detect automatically", "فقط فیلم": "Movies only", "فقط سریال": "Series only", "پوشه‌های کتابخانه": "Library folders",
  "زیرپوشه‌ها هم خوانده می‌شوند. اگر پوشه‌ای فقط سریال یا فقط فیلم دارد، نوعش را مشخص کنید تا تشخیص دقیق‌تر شود.": "Subfolders are read too. If a folder holds only series or only movies, set its type for better detection.",
  "آخرین اسکن": "last scan", "پیدا نشد (دیسک وصل نیست؟)": "Not found (drive not connected?)", "حذف از کتابخانه": "Remove from library",
  "هنوز پوشه‌ای اضافه نشده است.": "No folders added yet.",
  "امتیاز، ژانر، خلاصهٔ داستان و بازیگران از IMDb گرفته می‌شود. اگر کلید TMDB را در تنظیمات وارد کنید، پوستر، تصویر پس‌زمینه و خلاصهٔ فارسی از TMDB گرفته می‌شود و نام‌های فارسی هم پیدا می‌شوند.":
    "Ratings, genres, plots and cast come from IMDb. With a TMDB key in the settings, posters, backdrops and Persian plots come from TMDB, and Persian names are found too.",
  "دریافت برای عنوان‌های جدید": "Fetch for new titles", "تلاش دوباره برای پیدانشده‌ها": "Retry titles not found",
  "به‌روزرسانی همه (امتیازها)": "Refresh all (ratings)", "پوستر و پس‌زمینه از": "Posters and backdrops from",
  "در حال اسکن دوباره…": "Rescanning…", "این پوشه از کتابخانه حذف شود؟ (فایل‌ها پاک نمی‌شوند)": "Remove this folder from the library? (Files are not deleted)",
  "حذف": "Remove", "پوشهٔ فیلم‌ها را انتخاب کنید": "Choose a movie folder", "این پوشه چه دارد؟": "What does this folder hold?",
  "هر دو (خودکار)": "Both (automatic)", "افزودن و اسکن": "Add and scan", "در حال اسکن…": "Scanning…", "فایل پیدا شد": "files found",
  "عنوان جدید": "new titles", "دریافت اطلاعات در حال انجام است": "Already fetching data", "عنوان از": "titles of", "دریافت شد": "received",
  // settings
  "ظاهر": "Appearance", "همهٔ رنگ‌های برنامه از رنگ اصلی ساخته می‌شوند.": "Every colour in the app is made from the main colour.",
  "پوسته": "Theme", "تیره": "Dark", "روشن": "Light", "مثل ویندوز": "Like Windows", "رنگ اصلی": "Main colour", "رنگ دلخواه": "Custom colour",
  "با لغزنده هر رنگی را انتخاب کنید": "Pick any colour with the slider", "پیش‌فرض": "Default", "اندازهٔ متن": "Text size",
  "کوچک": "Small", "متوسط": "Medium", "بزرگ": "Large", "اندازهٔ پوسترها": "Poster size", "گوشه‌ها": "Corners", "تیز": "Sharp", "گرد": "Round",
  "پس‌زمینهٔ محو پوستر": "Blurred poster background", "پوستر فیلم به‌صورت محو پشت صفحه": "The poster, blurred, behind the page",
  "انیمیشن‌ها": "Animations", "نمایش امتیاز روی پوستر": "Show rating on posters", "نمایش کیفیت و دوبله روی پوستر": "Show quality and dubbing on posters",
  "پخش‌کنندهٔ داخلی بیشتر فایل‌های MP4 و MKV با تصویر H.264 را پخش می‌کند. برای فایل‌هایی با صدای AC3/DTS، چند صدا (دوبله و اصلی) یا HEVC بهتر است با برنامهٔ سیستم (مثل VLC یا PotPlayer) پخش شوند.":
    "The built-in player plays most MP4 and MKV files with H.264 video. Files with AC3/DTS audio, several audio tracks or HEVC play better in a system player (such as VLC or PotPlayer).",
  "پخش‌کنندهٔ پیش‌فرض": "Default player", "داخلی فیلمام": "Filmam built-in", "برنامهٔ پیش‌فرض ویندوز": "Windows default app",
  "پخش خودکار قسمت بعد": "Play next episode automatically", "در سریال‌ها": "In series", "پرش عقب و جلو": "Skip back and forward",
  "دکمه‌های پلیر و کلیدهای ← →": "Player buttons and the ← → keys",
  "۵ ثانیه": "5 s", "۱۰ ثانیه": "10 s", "۱۵ ثانیه": "15 s", "۳۰ ثانیه": "30 s", "۱ دقیقه": "1 min",
  "اینترنت و": "Internet and", "اگر IMDb باز نمی‌شود، آدرس پروکسی": "If IMDb does not open, enter a proxy address",
  "مثلاً برنامهٔ VPN روی": "for example a VPN app on", "را وارد کنید. خالی بماند از تنظیم پروکسی ویندوز استفاده می‌شود.": ". Left empty, the Windows proxy setting is used.",
  "پروکسی": "Proxy", "آزمایش": "Test", "کلید TMDB": "TMDB key",
  "برای پوستر، پس‌زمینه و خلاصهٔ فارسی. رایگان از themoviedb.org ← Settings ← API": "For posters, backdrops and Persian plots. Free from themoviedb.org → Settings → API",
  "یا": "or", "دریافت خودکار اطلاعات": "Fetch data automatically", "بعد از اسکن، برای عنوان‌های جدید": "After a scan, for new titles",
  "عنوان‌های مخفی فقط با رمز دیده می‌شوند.": "Hidden titles can only be seen with the password.", "قفل خودکار": "Auto-lock",
  "بعد از وارد کردن رمز، تا این مدت بعد از آخرین استفاده دوباره رمز پرسیده نمی‌شود": "After the password is entered, it is not asked again for this long after the last use",
  "۵ دقیقه": "5 min", "۱۵ دقیقه": "15 min", "۳۰ دقیقه": "30 min", "۱ ساعت": "1 hour", "تا بستن برنامه": "Until the app closes",
  "رمز": "Password", "رمز گذاشته شده است": "A password is set", "هنوز رمزی گذاشته نشده": "No password set yet", "تغییر رمز": "Change password",
  "گذاشتن رمز": "Set password", "دربارهٔ فیلمام": "About Filmam", "زبان": "Language", "زبان برنامه": "App language",
  "نسخهٔ ۰٫۳ · کلیدهای میانبر پخش‌کننده: فاصله (پخش/مکث)، ← → (پرش)، ↑ ↓ (صدا)، X (سرعت ۲ برابر)، [ ] (کم و زیاد کردن سرعت)، C (زیرنویس)، G و H (جلو و عقب بردن زیرنویس)، F (تمام‌صفحه)، N (قسمت بعد)، Esc (بستن).":
    "Version 0.3 · Player keys: Space (play/pause), ← → (skip), ↑ ↓ (volume), X (2x speed), [ ] (speed down/up), C (subtitles), G and H (subtitle earlier/later), F (full screen), N (next episode), Esc (close).",
  "در حال آزمایش…": "Testing…", "اتصال به IMDb برقرار است": "IMDb is reachable", "IMDb پاسخ داد اما نتیجه‌ای نبود": "IMDb answered with no results",
  "کلید TMDB کار می‌کند": "The TMDB key works", "TMDB پاسخ داد اما نتیجه‌ای نبود": "TMDB answered with no results",
  "ذخیره شد. برای گرفتن پوسترهای TMDB به صفحهٔ پوشه‌ها بروید.": "Saved. Go to Folders to fetch TMDB posters.",
  // player
  "فایلی برای پخش نیست": "No file to play", "بستن (Esc)": "Close (Esc)", "سرعت دو برابر (X)": "Double speed (X)", "زیرنویس (C)": "Subtitles (C)",
  "قسمت قبل": "Previous", "قسمت بعد": "Next episode", "برنامهٔ سیستم": "System player", "تمام‌صفحه (F)": "Full screen (F)",
  "ثانیه عقب (←)": "s back (←)", "پخش/مکث (فاصله)": "Play/pause (Space)", "ثانیه جلو (→)": "s forward (→)",
  "پخش‌کنندهٔ داخلی نمی‌تواند این فایل را پخش کند": "The built-in player can't play this file",
  "قالب تصویر یا صدای این فایل (مثلاً HEVC، AC3 یا DTS) در پخش‌کنندهٔ داخلی پشتیبانی نمی‌شود. آن را با برنامهٔ سیستم پخش کنید.":
    "Its video or audio format (such as HEVC, AC3 or DTS) is not supported by the built-in player. Play it in the system player.",
  "قسمت بعد تا": "Next episode in", "ثانیهٔ دیگر": "seconds", "پخش الان": "Play now", "لغو": "Cancel", "سرعت": "Speed",
  "تأخیر زیرنویس": "Subtitle delay", "بدون زیرنویس": "No subtitles", "انتخاب فایل زیرنویس…": "Choose subtitle file…",
  "اندازه": "Size", "ارتفاع": "Height", "پس‌زمینه": "Background", "رنگ": "Colour", "فونت": "Font", "پیدا": "Peyda",
  "هم‌زمانی": "Sync", "صفر کردن هم‌زمانی": "Reset sync", "زیرنویس اضافه شد": "Subtitle added", "مکث": "Paused", "صدا": "Volume",
  "بی‌صدا": "Muted", "فارسی": "Persian",
  // hidden
  "باز است": "Unlocked", "این عنوان‌ها در خانه، جستجو و فهرست‌ها نشان داده نمی‌شوند.": "These titles are not shown on Home, in search or in lists.",
  "قفل کردن": "Lock", "گذاشتن رمز برای بخش مخفی": "Set a password for the hidden section", "رمز بخش مخفی": "Hidden section password",
  "این رمز برای دیدن عنوان‌های مخفی لازم است. آن را فراموش نکنید.": "This password is needed to see hidden titles. Don't forget it.",
  "تکرار رمز": "Repeat password", "ذخیرهٔ رمز": "Save password", "باز کردن": "Unlock", "دو رمز یکی نیستند": "The passwords don't match",
  "برای دیدن عنوان‌های این بخش رمز را وارد کنید.": "Enter the password to see the titles in this section.",
  "فیلم‌ها و سریال‌هایی را که نمی‌خواهید همه ببینند اینجا بگذارید. اول یک رمز انتخاب کنید.": "Keep movies and series here that you don't want everyone to see. First choose a password.",
  "وارد کردن رمز": "Enter password", "تغییر رمز بخش مخفی": "Change hidden section password", "رمز فعلی": "Current password",
  "رمز جدید": "New password", "تکرار رمز جدید": "Repeat new password", "دو رمز جدید یکی نیستند": "The new passwords don't match",
  "رمز تغییر کرد": "Password changed", "اسکن تمام شد:": "Scan finished:", "فایل جدید": "new files", "فایل حذف‌شده": "files removed",
  // backend messages
  "آدرس تصویر باید با http شروع شود": "The image address must start with http", "آدرس پروکسی درست نیست": "The proxy address is not valid",
  "ابتدا برای بخش مخفی رمز بگذارید": "Set a password for the hidden section first", "ابتدا کلید TMDB را در تنظیمات وارد کنید": "Enter a TMDB key in the settings first",
  "اتصال به TMDB برقرار نشد. اینترنت یا تنظیم پروکسی را بررسی کنید.": "Could not reach TMDB. Check the internet or the proxy setting.",
  "اتصال به اینترنت برقرار نشد. اینترنت یا تنظیم پروکسی را بررسی کنید.": "Could not connect. Check the internet or the proxy setting.",
  "اطلاعات این عنوان از IMDb خوانده نشد": "Could not read this title from IMDb", "این آدرس تصویر نیست": "This address is not an image",
  "این فایل تصویر نیست": "This file is not an image", "این فایل زیرنویس خوانده نشد (SRT، VTT، ASS)": "Could not read this subtitle file (SRT, VTT, ASS)",
  "این پوشه قبلاً اضافه شده است": "This folder is already in the library", "این پوشه وجود ندارد": "This folder does not exist",
  "بخش مخفی قفل است": "The hidden section is locked", "تصویر خیلی بزرگ است": "The image is too large", "تنظیم ناشناخته": "Unknown setting",
  "رمز باید دست‌کم ۴ نویسه باشد": "The password must be at least 4 characters", "رمز درست نیست": "Wrong password",
  "رمز ذخیره‌شده خراب است": "The saved password is damaged", "رمز فعلی درست نیست": "The current password is wrong",
  "عنوانی با همین نام و نوع وجود دارد": "A title with this name and type already exists", "فایل خوانده نشد": "Could not read the file",
  "فایل پیدا نشد (شاید دیسک وصل نیست)": "File not found (the drive may not be connected)", "نام خالی است": "The name is empty",
  "پاسخ IMDb قابل خواندن نبود": "Could not read IMDb's answer", "کلید TMDB درست نیست": "The TMDB key is not valid",
  "کلید TMDB وارد نشده است": "No TMDB key entered", "یافت نشد": "Not found", "عدد درست نیست": "Not a valid number",
  // player (0.4)
  "پخش‌کنندهٔ فیلمام همهٔ فرمت‌ها را پخش می‌کند (HEVC، 4K، HDR، صدای AC3/DTS/TrueHD) و زیرنویس‌ها و صداهای داخل فایل را نشان می‌دهد. پخش‌کنندهٔ ساده فقط MP4 و MKV با تصویر H.264 را پخش می‌کند.": "The Filmam player plays every format (HEVC, 4K, HDR, AC3/DTS/TrueHD audio) and shows the subtitles and audio tracks inside the file. The simple player only plays MP4 and MKV with H.264 video.",
  "پخش‌کنندهٔ فیلمام در این نصب پیدا نشد": "The Filmam player was not found in this installation",
  "پخش‌کنندهٔ فیلمام (mpv) پیدا نشد": "The Filmam player (mpv) was not found",
  "فیلمام (حرفه‌ای)": "Filmam (pro)", "ساده": "Simple", "زبان صدا": "Audio language", "وقتی فایل چند صدا دارد": "When a file has several audio tracks",
  "دوبلهٔ فارسی": "Persian dub", "صدای اصلی": "Original audio", "زیرنویس داخل فایل یا کنار آن": "Subtitles inside the file or next to it",
  "انگلیسی": "English", "خاموش": "Off", "اندازهٔ زیرنویس": "Subtitle size", "خیلی بزرگ": "Very large", "رنگ زیرنویس": "Subtitle colour",
  "پس‌زمینهٔ زیرنویس": "Subtitle background", "بدون": "None", "کم": "Light", "پررنگ": "Strong", "تمام‌صفحه": "Full screen",
  "پخش‌کنندهٔ فیلمام تمام‌صفحه باز شود": "Open the Filmam player in full screen", "در حال باز کردن پخش‌کننده…": "Opening the player…",
  "کلیدها: Space توقف · ← → پرش · ↑ ↓ صدا · X سرعت دو برابر · A انتخاب صدا · C انتخاب زیرنویس · V نمایش زیرنویس · G/H جابه‌جایی زمان زیرنویس · N/P قسمت بعد و قبل · F تمام‌صفحه · کلیک راست منو": "Keys: Space pause · ← → skip · ↑ ↓ volume · X double speed · A audio track · C subtitles · V show subtitles · G/H subtitle timing · N/P next and previous episode · F full screen · right click menu",
};

// Messages from the app core that carry details after a fixed start.
const EN_PREFIX = [
  ["خطای شبکه: ", "Network error: "], ["خطای TMDB: ", "TMDB error: "], ["خطای پایگاه داده: ", "Database error: "],
  ["پخش نشد: ", "Could not play: "], ["خطا در رمزنگاری: ", "Encryption error: "],
];

/** Translates a Persian UI string (the key) into the current language. */
function tr(fa) {
  if (LANG !== "en") return fa;
  const s = String(fa);
  if (s in EN) return EN[s];
  for (const [p, e] of EN_PREFIX) if (s.startsWith(p)) return e + s.slice(p.length);
  return s;
}

document.documentElement.lang = LANG;
document.documentElement.dir = LANG === "en" ? "ltr" : "rtl";

/** Translates the static text of index.html. */
function translateStatic(root = document.body) {
  if (LANG !== "en") return;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const k = n.nodeValue.trim();
    if (k && k in EN) n.nodeValue = n.nodeValue.replace(k, EN[k]);
  }
  root.querySelectorAll("[title],[placeholder]").forEach((el) => {
    for (const a of ["title", "placeholder"]) {
      const v = el.getAttribute(a);
      if (v && v in EN) el.setAttribute(a, EN[v]);
    }
  });
  const brand = root.querySelector(".brand b");
  if (brand) brand.textContent = "Filmam";
  const sub = root.querySelector(".brand small");
  if (sub) sub.textContent = "Movie library";
}
