//! The six interface languages from the web app, embedded for the native UI.
//!
//! The locale files are positional arrays: entry `i` is one phrase, and the
//! same index in every language translates the English phrase at that index.
//! We build an English-to-translated map once per language and look up labels
//! by their English text. Unknown labels fall back to the original text, so
//! project names, track names and messages keep what they hold.

use eframe::egui;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locale {
    En,
    Ru,
    Zh,
    Es,
    Fr,
    Ar,
}

impl Locale {
    pub const ALL: [Locale; 6] = [
        Locale::En,
        Locale::Ru,
        Locale::Zh,
        Locale::Es,
        Locale::Fr,
        Locale::Ar,
    ];

    /// Stable code stored in settings and used by the web app.
    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Ru => "ru",
            Locale::Zh => "zh-Hans",
            Locale::Es => "es",
            Locale::Fr => "fr",
            Locale::Ar => "ar",
        }
    }

    /// The language name in its own language, as shown in the Language menu.
    pub fn label(self) -> &'static str {
        match self {
            Locale::En => "English",
            Locale::Ru => "Русский",
            Locale::Zh => "简体中文",
            Locale::Es => "Español",
            Locale::Fr => "Français",
            Locale::Ar => "العربية",
        }
    }

    pub fn from_code(code: &str) -> Option<Locale> {
        let lower = code.trim().to_ascii_lowercase();
        match lower.as_str() {
            "en" | "en-us" | "en-gb" => Some(Locale::En),
            "ru" | "ru-ru" => Some(Locale::Ru),
            "zh" | "zh-hans" | "zh-cn" | "zh-sg" => Some(Locale::Zh),
            "es" | "es-es" | "es-mx" => Some(Locale::Es),
            "fr" | "fr-fr" => Some(Locale::Fr),
            "ar" | "ar-sa" => Some(Locale::Ar),
            _ => None,
        }
    }

    fn index(self) -> usize {
        match self {
            Locale::En => 0,
            Locale::Ru => 1,
            Locale::Zh => 2,
            Locale::Es => 3,
            Locale::Fr => 4,
            Locale::Ar => 5,
        }
    }
}

static ACTIVE: AtomicU8 = AtomicU8::new(0);

pub fn active_locale() -> Locale {
    match ACTIVE.load(Ordering::Relaxed) {
        1 => Locale::Ru,
        2 => Locale::Zh,
        3 => Locale::Es,
        4 => Locale::Fr,
        5 => Locale::Ar,
        _ => Locale::En,
    }
}

pub fn set_locale(locale: Locale) {
    ACTIVE.store(locale.index() as u8, Ordering::Relaxed);
}

struct Catalogs {
    /// One map per locale. Index 0 (English) is empty; `tr` returns the key.
    maps: [HashMap<String, String>; 6],
}

const EN_JSON: &str = include_str!("../../src/locales/en.json");
const RU_JSON: &str = include_str!("../../src/locales/ru.json");
const ZH_JSON: &str = include_str!("../../src/locales/zh.json");
const ES_JSON: &str = include_str!("../../src/locales/es.json");
const FR_JSON: &str = include_str!("../../src/locales/fr.json");
const AR_JSON: &str = include_str!("../../src/locales/ar.json");

/// Native-only labels that the HTML catalogue does not carry verbatim.
/// Each row: English key, then Russian, Chinese, Spanish, French, Arabic.
const EXTRA: &[(&str, [&str; 5])] = &[
    ("+ Add clip", ["+ Клип", "+ 片段", "+ Clip", "+ Clip", "+ مقطع"]),
    ("+ Add lane", ["+ Дорожка", "+ 音频轨", "+ Pista", "+ Piste", "+ مسار"]),
    ("+ Add route", ["+ Маршрут", "+ 路由", "+ Ruta", "+ Route", "+ مسار"]),
    ("+ Add slot", ["+ Слот", "+ 槽位", "+ Ranura", "+ Emplacement", "+ خانة"]),
    ("+ Add zone", ["+ Зона", "+ 区域", "+ Zona", "+ Zone", "+ منطقة"]),
    ("+ New", ["+ Новый", "+ 新建", "+ Nuevo", "+ Nouveau", "+ جديد"]),
    ("+ New instrument", ["+ Инструмент", "+ 新建乐器", "+ Instrumento", "+ Instrument", "+ آلة"]),
    ("+ New pattern", ["+ Паттерн", "+ 新建样式", "+ Patrón", "+ Motif", "+ نمط"]),
    ("+ Oct", ["+ Окт", "+ 八度", "+ Oct", "+ Oct", "+ أوكتاف"]),
    ("- Oct", ["− Окт", "− 八度", "− Oct", "− Oct", "− أوكتاف"]),
    ("+ Scope", ["+ Осциллограф", "+ 示波器", "+ Osciloscopio", "+ Oscilloscope", "+ راسم"]),
    ("- Remove", ["− Убрать", "− 移除", "− Quitar", "− Retirer", "− إزالة"]),
    ("Audio clips", ["Аудиоклипы", "音频片段", "Clips de audio", "Clips audio", "مقاطع صوتية"]),
    ("Clear lane", ["Очистить дорожку", "清除音频轨", "Limpiar pista", "Effacer la piste", "مسح المسار"]),
    ("Down", ["Вниз", "下移", "Bajar", "Descendre", "أسفل"]),
    ("Up", ["Вверх", "上移", "Subir", "Monter", "أعلى"]),
    ("Move Down", ["Ниже", "下移", "Bajar", "Descendre", "أسفل"]),
    ("Move Up", ["Выше", "上移", "Subir", "Monter", "أعلى"]),
    ("Duplicate", ["Дублировать", "复制", "Duplicar", "Dupliquer", "تكرار"]),
    ("Empty pattern", ["Пустой паттерн", "空样式", "Patrón vacío", "Motif vide", "نمط فارغ"]),
    ("Insert chain", ["Цепочка вставок", "插入链", "Cadena de inserción", "Chaîne d’insertion", "سلسلة الإدراج"]),
    ("New", ["Новый", "新建", "Nuevo", "Nouveau", "جديد"]),
    ("No insert devices", ["Нет устройств вставки", "没有插入设备", "Sin dispositivos de inserción", "Aucun appareil d’insertion", "لا توجد أجهزة إدراج"]),
    ("No instruments", ["Нет инструментов", "没有乐器", "Sin instrumentos", "Aucun instrument", "لا توجد آلات"]),
    ("No patterns", ["Нет паттернов", "没有样式", "Sin patrones", "Aucun motif", "لا توجد أنماط"]),
    ("No sample zones", ["Нет зон сэмплов", "没有采样区域", "Sin zonas de muestra", "Aucune zone d’échantillon", "لا توجد مناطق عينات"]),
    ("OSCILLATOR", ["ОСЦИЛЛЯТОР", "振荡器", "OSCILADOR", "OSCILLATEUR", "مذبذب"]),
    ("SAMPLER", ["СЭМПЛЕР", "采样器", "SAMPLER", "ÉCHANTILLONNEUR", "عينة"]),
    ("SOLO ACTIVE", ["СОЛО АКТИВНО", "独奏激活", "SOLO ACTIVO", "SOLO ACTIF", "عزل نشط"]),
    ("Open Arranger", ["Открыть аранжировщик", "打开编曲器", "Abrir arreglista", "Ouvrir l’arrangeur", "فتح المنسّق"]),
    ("Open Mixer", ["Открыть микшер", "打开混音器", "Abrir mezclador", "Ouvrir le mixeur", "فتح المازج"]),
    ("Open Pattern", ["Открыть паттерн", "打开样式", "Abrir patrón", "Ouvrir le motif", "فتح النمط"]),
    ("Open in Pattern", ["Открыть в паттерне", "在样式中打开", "Abrir en patrón", "Ouvrir dans le motif", "فتح في النمط"]),
    ("Open guide", ["Открыть гид", "打开指南", "Abrir guía", "Ouvrir le guide", "فتح الدليل"]),
    ("Order & pattern", ["Порядок и паттерн", "顺序与样式", "Orden y patrón", "Ordre et motif", "الترتيب والنمط"]),
    ("Pattern has no lines", ["В паттерне нет строк", "样式没有行", "El patrón no tiene filas", "Le motif n’a pas de lignes", "النمط بلا أسطر"]),
    ("Prefs", ["Настр.", "偏好", "Prefs", "Préfs", "تفضيلات"]),
    ("READY", ["ГОТОВ", "就绪", "LISTO", "PRÊT", "جاهز"]),
    ("Routing & returns", ["Маршрутизация и возвраты", "路由与返回", "Ruteo y retornos", "Routage et retours", "التوجيه والمرتجعات"]),
    ("Sample bank", ["Банк сэмплов", "采样库", "Banco de muestras", "Banque d’échantillons", "بنك العينات"]),
    ("The order is empty", ["Порядок пуст", "顺序为空", "El orden está vacío", "L’ordre est vide", "الترتيب فارغ"]),
    ("Voice filter", ["Фильтр голоса", "声音滤波器", "Filtro de voz", "Filtre de voix", "مرشح الصوت"]),
    ("Wave / model", ["Волна / модель", "波形 / 模型", "Onda / modelo", "Onde / modèle", "موجة / نموذج"]),
    ("unsaved project", ["несохранённый проект", "未保存的项目", "proyecto sin guardar", "projet non enregistré", "مشروع غير محفوظ"]),
    ("On", ["Вкл", "开", "Sí", "Oui", "تشغيل"]),
    ("Blackman-Harris", ["Блэкман-Харрис", "布莱克曼-哈里斯", "Blackman-Harris", "Blackman-Harris", "بلاكمان-هاريس"]),
    ("Left/Right", ["Лево/Право", "左/右", "Izq./Der.", "Gauche/Droite", "يسار/يمين"]),
    ("Right/Left", ["Право/Лево", "右/左", "Der./Izq.", "Droite/Gauche", "يمين/يسار"]),
    ("Session", ["Сеанс", "会话", "Sesión", "Session", "الجلسة"]),
    ("Editing", ["Правка", "编辑", "Edición", "Édition", "التحرير"]),
    ("Appearance", ["Вид", "外观", "Apariencia", "Apparence", "المظهر"]),
    ("Audio host", ["Аудиохост", "音频主机", "Host de audio", "Hôte audio", "مضيف الصوت"]),
    ("Octave", ["Октава", "八度", "Octava", "Octave", "أوكتاف"]),
    ("Step", ["Шаг", "步进", "Paso", "Pas", "خطوة"]),
    ("Piano scroll zoom", ["Масштаб Piano Scroll", "Piano Scroll 缩放", "Zoom de Piano Scroll", "Zoom de Piano Scroll", "تكبير Piano Scroll"]),
    ("Follow the playhead", ["Следовать за курсором", "跟随播放头", "Seguir el cursor", "Suivre la tête de lecture", "متابعة مؤشر التشغيل"]),
    ("Edit mode armed (note keys write cells)", ["Режим правки включён (клавиши пишут в ячейки)", "编辑模式已启用（音符键写入单元格）", "Modo de edición activo (las teclas escriben celdas)", "Mode édition actif (les touches écrivent dans les cellules)", "وضع التحرير مفعّل (مفاتيح النوتات تكتب في الخلايا)"]),
    ("Loop the song", ["Цикл всей песни", "循环整首歌曲", "Repetir la canción", "Boucler le morceau", "تكرار الأغنية"]),
    ("Loop the selected pattern slot", ["Цикл выбранного слота паттерна", "循环所选样式槽位", "Repetir la ranura de patrón seleccionada", "Boucler l’emplacement de motif sélectionné", "تكرار خانة النمط المحددة"]),
    ("Gain dB", ["Усиление дБ", "增益 dB", "Ganancia dB", "Gain dB", "الكسب dB"]),
    ("Tune ¢", ["Строй ¢", "调音 ¢", "Afinación ¢", "Accord ¢", "الضبط ¢"]),
    ("Grain ms", ["Зерно мс", "颗粒 ms", "Grano ms", "Grain ms", "حبيبة ms"]),
    ("from", ["от", "从", "desde", "de", "من"]),
    ("to", ["до", "到", "hasta", "à", "إلى"]),
    ("Row", ["Строка", "行", "Fila", "Ligne", "سطر"]),
    ("Offset", ["Смещение", "偏移", "Desfase", "Décalage", "إزاحة"]),
    ("Pitch ¢", ["Высота ¢", "音高 ¢", "Tono ¢", "Hauteur ¢", "الطبقة ¢"]),
    ("Speed", ["Скорость", "速度", "Velocidad", "Vitesse", "السرعة"]),
    ("Length", ["Длина", "长度", "Duración", "Durée", "الطول"]),
    ("Clips", ["Клипы", "片段", "Clips", "Clips", "مقاطع"]),
    ("Lanes", ["Дорожки", "音频轨", "Pistas", "Pistes", "مسارات"]),
    ("Samples", ["Сэмплы", "采样", "Muestras", "Échantillons", "عينات"]),
    ("Use for instrument", ["Использовать для инструмента", "用作乐器", "Usar para instrumento", "Utiliser pour l’instrument", "استخدام للآلة"]),
    ("Add to FX chain", ["Добавить в FX-цепочку", "添加到效果链", "Añadir a la cadena FX", "Ajouter à la chaîne FX", "إضافة إلى سلسلة المؤثرات"]),
    ("Plugins", ["Плагины", "插件", "Plugins", "Plugins", "إضافات"]),
    ("+ Plugin...", ["+ Плагин...", "+ 插件...", "+ Plugin...", "+ Plugin...", "+ إضافة..."]),
    ("Plugin instrument…", ["Плагин-инструмент…", "插件乐器…", "Instrumento plugin…", "Instrument plugin…", "آلة إضافة…"]),
    ("PLUGIN", ["ПЛАГИН", "插件", "PLUGIN", "PLUGIN", "إضافة"]),
    ("For instrument", ["Для инструмента", "用于乐器", "Para instrumento", "Pour l’instrument", "للآلة"]),
    ("For effect chain of", ["Для цепочки эффектов", "用于效果链", "Para la cadena de efectos de", "Pour la chaîne d’effets de", "لسلسلة مؤثرات"]),
    ("Sound source", ["Источник звука", "音源", "Fuente de sonido", "Source sonore", "مصدر الصوت"]),
    ("hosted plugin sources", ["размещённые плагины", "托管的插件音源", "fuentes de plugins alojados", "sources de plugins hébergés", "مصادر الإضافات المستضافة"]),
    ("WELCOME TO", ["ДОБРО ПОЖАЛОВАТЬ", "欢迎使用", "BIENVENIDO A", "BIENVENUE", "مرحبًا بك في"]),
    ("MICROTONAL TRACKER", ["МИКРОТОНОВЫЙ ТРЕКЕР", "微分音追踪器", "TRACKER MICROTONAL", "TRACKER MICROTONAL", "متتبّع دقيق النغمات"]),
    ("Write notes in any tuning, shape chords in the wheel, and mix through sends, VCAs and returns. Every song is a .drmi file you can reopen here or in the browser app.", ["Пишите ноты в любом строе, стройте аккорды в колесе и сводите через посылы, VCA и возвраты. Каждая песня — файл .drmi, который можно открыть здесь или в браузере.", "在任意律制中写入音符，在车轮中构建和弦，并通过发送、VCA 与返回混音。每首歌曲都是一个 .drmi 文件，可在此处或浏览器应用中重新打开。", "Escribe notas en cualquier afinación, forma acordes en la rueda y mezcla con envíos, VCAs y retornos. Cada canción es un archivo .drmi que puedes reabrir aquí o en la app del navegador.", "Écrivez des notes dans n’importe quel accord, dessinez des accords dans la roue et mixez via envois, VCA et retours. Chaque morceau est un fichier .drmi que vous rouvrez ici ou dans l’app navigateur.", "اكتب النوتات بأي ضبط، وشكّل الكوردات في العجلة، وامزج عبر الإرسالات وVCA والمرتجعات. كل أغنية ملف .drmi يمكن فتحه هنا أو في تطبيق المتصفح."]),
    ("ANY EDO TUNING", ["ЛЮБОЙ СТРОЙ EDO", "任意 EDO 律制", "CUALQUIER AFINACIÓN EDO", "TOUT ACCORD EDO", "أي ضبط EDO"]),
    ("PIANO ROLL + CHORDS", ["ПИАНО-РОЛЛ + АККОРДЫ", "钢琴卷帘 + 和弦", "PIANO ROLL + ACORDES", "PIANO ROLL + ACCORDS", "بيانو رول + كوردات"]),
    ("MIXER + FX + PAULSTRETCH", ["МИКШЕР + FX + PAULSTRETCH", "混音器 + 效果 + PAULSTRETCH", "MEZCLADOR + FX + PAULSTRETCH", "MIXEUR + FX + PAULSTRETCH", "مازج + مؤثرات + PAULSTRETCH"]),
    ("NEW SONG", ["НОВАЯ ПЕСНЯ", "新歌曲", "CANCIÓN NUEVA", "NOUVEAU MORCEAU", "أغنية جديدة"]),
    ("FROM DISK", ["С ДИСКА", "来自磁盘", "DESDE DISCO", "DEPUIS LE DISQUE", "من القرص"]),
    ("BUILT-IN DEMO", ["ВСТРОЕННОЕ ДЕМО", "内置演示", "DEMO INTEGRADA", "DÉMO INTÉGRÉE", "عرض تجريبي مدمج"]),
    ("Open project", ["Открыть проект", "打开项目", "Abrir proyecto", "Ouvrir un projet", "فتح مشروع"]),
    ("A clean 12-EDO song with one track and one synth.", ["Чистая песня в 12-EDO: одна дорожка и один синтезатор.", "干净的 12-EDO 歌曲，含一条音轨和一个合成器。", "Una canción limpia en 12-EDO con una pista y un sintetizador.", "Un morceau vierge en 12-EDO avec une piste et un synthé.", "أغنية نظيفة بضبط 12-EDO مع مسار وآلة تصنيع واحدة."]),
    ("Choose a .drmi song from disk and keep editing.", ["Выберите песню .drmi на диске и продолжайте работу.", "从磁盘选择 .drmi 歌曲并继续编辑。", "Elige una canción .drmi del disco y sigue editando.", "Choisissez un morceau .drmi sur le disque et continuez l’édition.", "اختر أغنية .drmi من القرص وتابع التحرير."]),
    ("Each palette recolours the cards, pattern grid, piano scroll, meters and controls. Light palettes use dark ink on paper-like surfaces.", ["Каждая палитра перекрашивает карточки, сетку паттерна, Piano Scroll, метры и элементы управления. Светлые палитры используют тёмные чернила на бумажных поверхностях.", "每个调色板都会重新着色卡片、样式网格、Piano Scroll、电平表和控件。浅色调色板在纸质表面上使用深色墨水。", "Cada paleta recolorea las tarjetas, la cuadrícula del patrón, Piano Scroll, los medidores y los controles. Las paletas claras usan tinta oscura sobre superficies de papel.", "Chaque palette recolore les cartes, la grille du motif, Piano Scroll, les vumètres et les contrôles. Les palettes claires utilisent une encre foncée sur des surfaces papier.", "تعيد كل لوحة تلوين البطاقات وشبكة النمط وPiano Scroll والمقاييس وعناصر التحكم. تستخدم اللوحات الفاتحة حبرًا داكنًا على أسطح ورقية."]),
    ("palettes, applied at once", ["палитры, применяются сразу", "个调色板，立即应用", "paletas, se aplican al instante", "palettes, appliquées aussitôt", "لوحة، تُطبَّق فورًا"]),
    ("LIGHT", ["СВЕТЛАЯ", "浅色", "CLARO", "CLAIR", "فاتح"]),
    ("DARK", ["ТЁМНАЯ", "深色", "OSCURO", "SOMBRE", "داكن"]),
    ("equal steps", ["равные шаги", "等分步进", "pasos iguales", "pas égaux", "خطوات متساوية"]),
    ("custom steps", ["свои шаги", "自定义步进", "pasos propios", "pas personnalisés", "خطوات مخصصة"]),
    ("Tuning name", ["Название строя", "律制名称", "Nombre de afinación", "Nom de l’accord", "اسم الضبط"]),
    ("Temperament", ["Темперамент", "律制", "Temperamento", "Tempérament", "السلم المعدّل"]),
    ("Maqam", ["Макам", "木卡姆", "Maqam", "Maqâm", "مقام"]),
    ("My tunings", ["Мои строи", "我的律制", "Mis afinaciones", "Mes accords", "ضبوطاتي"]),
    ("Discard & continue", ["Сбросить и продолжить", "放弃并继续", "Descartar y continuar", "Abandonner et continuer", "تجاهل والمتابعة"]),
    ("Esc closes this screen · your current song stays open until you choose above", ["Esc закрывает экран · текущая песня остаётся открытой, пока вы не выберете вариант выше", "Esc 关闭此屏幕 · 在选择上方的选项前，当前歌曲保持打开", "Esc cierra esta pantalla · la canción actual sigue abierta hasta que elijas arriba", "Échap ferme cet écran · le morceau actuel reste ouvert jusqu’à votre choix ci-dessus", "Esc يغلق هذه الشاشة · تبقى أغنيتك الحالية مفتوحة حتى تختار أعلاه"]),
    ("Plaits engines", ["Движки Plaits", "Plaits 引擎", "Motores Plaits", "Moteurs Plaits", "محرّكات Plaits"]),
    ("Legacy waves", ["Старые волны", "旧波形", "Ondas clásicas", "Ondes héritées", "موجات قديمة"]),
    ("vector figure · stored with this song", ["векторная фигура · хранится в песне", "矢量图形 · 保存在歌曲中", "figura vectorial · guardada en la canción", "figure vectorielle · enregistrée avec le morceau", "شكل متجهي · محفوظ مع الأغنية"]),
    ("drag the pad: time across, level up and down", ["тяните поле: время по горизонтали, уровень по вертикали", "拖动面板：横向为时间，纵向为电平", "arrastra el panel: tiempo en horizontal, nivel en vertical", "glissez le pad : le temps en horizontal, le niveau en vertical", "اسحب اللوحة: الزمن أفقيًا والمستوى عموديًا"]),
    ("Display device. It stays in the chain and is saved with the song.", ["Устройство отображения. Оно остаётся в цепочке и сохраняется в песне.", "显示设备。它保留在链中并随歌曲保存。", "Dispositivo de visualización. Permanece en la cadena y se guarda con la canción.", "Appareil d’affichage. Il reste dans la chaîne et est enregistré avec le morceau.", "جهاز عرض. يبقى في السلسلة ويُحفظ مع الأغنية."]),
    ("MIDI input", ["MIDI-вход", "MIDI 输入", "Entrada MIDI", "Entrée MIDI", "إدخال MIDI"]),
    ("All devices", ["Все устройства", "所有设备", "Todos los dispositivos", "Tous les appareils", "كل الأجهزة"]),
    ("not connected", ["не подключено", "未连接", "no conectado", "non connecté", "غير متصل"]),
    ("MIDI controllers connect through edo-host.", ["MIDI-контроллеры подключаются через edo-host.", "MIDI 控制器通过 edo-host 连接。", "Los controladores MIDI se conectan a través de edo-host.", "Les contrôleurs MIDI se connectent via edo-host.", "تتصل وحدات تحكم MIDI عبر edo-host."]),
    ("No controller open. Connect a MIDI keyboard; the host picks it up in a few seconds.", ["Контроллер не открыт. Подключите MIDI-клавиатуру; хост найдёт её через несколько секунд.", "未打开控制器。请连接 MIDI 键盘，宿主会在几秒内识别。", "Ningún controlador abierto. Conecta un teclado MIDI; el host lo detecta en unos segundos.", "Aucun contrôleur ouvert. Connectez un clavier MIDI ; l’hôte le détecte en quelques secondes.", "لا توجد وحدة تحكم مفتوحة. صل لوحة مفاتيح MIDI وسيتعرّف عليها المضيف خلال ثوانٍ."]),
    ("Incoming notes play the current instrument and write at the cursor while EDIT is armed. Arm MIDI REC and Play to record a take.", ["Входящие ноты играют текущим инструментом и пишутся в курсор при включённом EDIT. Включите MIDI REC и Play для записи тейка.", "传入音符会演奏当前乐器，并在 EDIT 启用时写入光标处。启用 MIDI REC 和 Play 可录制片段。", "Las notas entrantes tocan el instrumento actual y escriben en el cursor con EDIT activo. Arma MIDI REC y Play para grabar una toma.", "Les notes reçues jouent l’instrument courant et s’écrivent au curseur quand EDIT est actif. Armez MIDI REC et Play pour enregistrer une prise.", "تعزف النوتات الواردة الآلة الحالية وتُكتب عند المؤشر عند تفعيل EDIT. جهّز MIDI REC وPlay لتسجيل لقطة."]),
    ("Services", ["Службы", "服务", "Servicios", "Services", "الخدمات"]),
    ("About Daruma Rusty", ["О Daruma Rusty", "关于 Daruma Rusty", "Acerca de Daruma Rusty", "À propos de Daruma Rusty", "حول Daruma Rusty"]),
    ("Quit Daruma Rusty", ["Завершить Daruma Rusty", "退出 Daruma Rusty", "Salir de Daruma Rusty", "Quitter Daruma Rusty", "إنهاء Daruma Rusty"]),
    ("Copy", ["Копировать", "复制", "Copiar", "Copier", "نسخ"]),
    ("Paste", ["Вставить", "粘贴", "Pegar", "Coller", "لصق"]),
    ("Select All", ["Выбрать все", "全选", "Seleccionar todo", "Tout sélectionner", "تحديد الكل"]),
    ("Close Window", ["Закрыть окно", "关闭窗口", "Cerrar ventana", "Fermer la fenêtre", "إغلاق النافذة"]),
    ("Minimize", ["Свернуть", "最小化", "Minimizar", "Réduire", "تصغير"]),
    ("Toggle Full Screen", ["Полноэкранный режим", "切换全屏", "Alternar pantalla completa", "Basculer en plein écran", "تبديل ملء الشاشة"]),
    ("Bring All to Front", ["Все окна на передний план", "前置全部窗口", "Traer todo al frente", "Tout amener au premier plan", "إحضار الكل إلى الأمام"]),
    ("Start Screen", ["Начальный экран", "起始屏幕", "Pantalla de inicio", "Écran d’accueil", "شاشة البداية"]),
    ("Transpose Down an Octave", ["Транспонировать на октаву вниз", "向下移八度", "Transportar una octava abajo", "Transposer une octave vers le bas", "نقل أوكتاف للأسفل"]),
    ("Transpose Up an Octave", ["Транспонировать на октаву вверх", "向上移八度", "Transportar una octava arriba", "Transposer une octave vers le haut", "نقل أوكتاف للأعلى"]),
    ("row", ["строка", "行", "fila", "ligne", "سطر"]),
    ("rows", ["строк", "行", "filas", "lignes", "أسطر"]),
    ("Nothing to undo", ["Нечего отменить", "没有可撤销的操作", "Nada que deshacer", "Rien à annuler", "لا شيء للتراجع عنه"]),
    ("Nothing to redo", ["Нечего повторить", "没有可重做的操作", "Nada que rehacer", "Rien à rétablir", "لا شيء للإعادة"]),
    ("Open the selected slot in the Pattern view", ["Открыть выбранный слот в виде паттерна", "在样式视图中打开所选槽位", "Abrir la ranura seleccionada en la vista Patrón", "Ouvrir l’emplacement sélectionné dans la vue Motif", "فتح الخانة المحددة في عرض النمط"]),
    ("Remove the selected order slot", ["Удалить выбранный слот порядка", "删除所选顺序槽位", "Eliminar la ranura de orden seleccionada", "Supprimer l’emplacement d’ordre sélectionné", "إزالة خانة الترتيب المحددة"]),
    ("Move the selected order slot up", ["Переместить выбранный слот порядка вверх", "将所选顺序槽位上移", "Mover la ranura de orden seleccionada hacia arriba", "Monter l’emplacement d’ordre sélectionné", "نقل خانة الترتيب المحددة لأعلى"]),
    ("Move the selected order slot down", ["Переместить выбранный слот порядка вниз", "将所选顺序槽位下移", "Mover la ranura de orden seleccionada hacia abajo", "Descendre l’emplacement d’ordre sélectionné", "نقل خانة الترتيب المحددة لأسفل"]),
    ("Click to select and edit this pattern", ["Нажмите, чтобы выбрать и изменить этот паттерн", "点击以选择并编辑此样式", "Haga clic para seleccionar y editar este patrón", "Cliquez pour sélectionner et modifier ce motif", "انقر لتحديد هذا النمط وتحريره"]),
    ("Tuning Editor…", ["Редактор настройки…", "调律编辑器…", "Editor de afinación…", "Éditeur d’accordage…", "محرر الضبط…"]),

];

fn parse_catalog(json: &str) -> Vec<String> {
    serde_json::from_str::<Vec<Value>>(json)
        .map(|values| {
            values
                .into_iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn catalogs() -> &'static Catalogs {
    static CELL: OnceLock<Catalogs> = OnceLock::new();
    CELL.get_or_init(|| {
        let en = parse_catalog(EN_JSON);
        let raw = [
            Vec::new(),
            parse_catalog(RU_JSON),
            parse_catalog(ZH_JSON),
            parse_catalog(ES_JSON),
            parse_catalog(FR_JSON),
            parse_catalog(AR_JSON),
        ];
        let mut maps: [HashMap<String, String>; 6] = std::array::from_fn(|_| HashMap::new());
        for (li, list) in raw.iter().enumerate().skip(1) {
            let map = &mut maps[li];
            for (i, key) in en.iter().enumerate() {
                if let Some(value) = list.get(i) {
                    if !key.is_empty() && !value.is_empty() {
                        map.entry(key.clone()).or_insert_with(|| value.clone());
                    }
                }
            }
            for (key, values) in EXTRA {
                map.insert((*key).to_string(), values[li - 1].to_string());
            }
        }
        Catalogs { maps }
    })
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn title_words(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first
                    .to_uppercase()
                    .chain(chars.flat_map(|c| c.to_lowercase()))
                    .collect::<String>(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn lookup<'a>(map: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    if let Some(hit) = map.get(key) {
        return Some(hit.as_str());
    }
    let lower = key.to_lowercase();
    if lower != key {
        if let Some(hit) = map.get(&lower) {
            return Some(hit.as_str());
        }
    }
    let cap = capitalize_first(&lower);
    if let Some(hit) = map.get(&cap) {
        return Some(hit.as_str());
    }
    let title = title_words(key);
    if let Some(hit) = map.get(&title) {
        return Some(hit.as_str());
    }
    if key.contains("...") {
        let ellipsis = key.replace("...", "…");
        if let Some(hit) = map.get(&ellipsis) {
            return Some(hit.as_str());
        }
    }
    None
}

fn translate(locale: Locale, key: &str) -> String {
    if locale == Locale::En {
        return key.to_string();
    }
    let cat = catalogs();
    let map = &cat.maps[locale.index()];
    if let Some(hit) = lookup(map, key) {
        return hit.to_string();
    }
    // Keep a leading "+ " or "- " marker when only the words exist.
    for prefix in ["+ ", "- "] {
        if let Some(rest) = key.strip_prefix(prefix) {
            if let Some(inner) = lookup(map, rest) {
                return format!("{prefix}{inner}");
            }
        }
    }
    key.to_string()
}

/// Translate an interface label. Unknown labels and all labels in English
/// come back unchanged.
pub fn tr(key: &str) -> String {
    translate(active_locale(), key)
}

/// Load a fallback font that carries Cyrillic, CJK and Arabic glyphs.
///
/// egui's bundled fonts cover Latin and Cyrillic but not Chinese or Arabic.
/// The system already ships a suitable font on macOS, Windows and common
/// Linux installs; when none is found, the text falls back to the default
/// fonts and untranslated glyphs may show as boxes.
pub fn install_fonts(ctx: &egui::Context) {
    let candidates: Vec<&str> = if cfg!(target_os = "macos") {
        vec![
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "/System/Library/Fonts/Supplemental/EuphemiaCAS.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/System/Library/Fonts/GeezaPro.ttc",
        ]
    } else if cfg!(target_os = "windows") {
        vec![
            "C:\\Windows\\Fonts\\msyh.ttc",
            "C:\\Windows\\Fonts\\tahoma.ttf",
            "C:\\Windows\\Fonts\\segoeui.ttf",
        ]
    } else {
        vec![
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        ]
    };
    let mut fonts = egui::FontDefinitions::default();
    // The bundled faces cover Runic, Ogham, Old Hungarian, Coptic, Gothic
    // and the Braille Glyphs column (plus the trigrams). They come before the
    // system fallback so those glyphs keep the app's own shapes in every theme.
    let scripts: [(&str, &'static [u8]); 6] = [
        (
            "script-runic",
            include_bytes!("../assets/fonts/NotoSansRunic-Regular.ttf"),
        ),
        (
            "script-ogham",
            include_bytes!("../assets/fonts/NotoSansOgham-Regular.ttf"),
        ),
        (
            "script-old-hungarian",
            include_bytes!("../assets/fonts/NotoSansOldHungarian-Regular.ttf"),
        ),
        (
            "script-coptic",
            include_bytes!("../assets/fonts/NotoSansCoptic-Regular.ttf"),
        ),
        (
            "script-gothic",
            include_bytes!("../assets/fonts/NotoSansGothic-Regular.ttf"),
        ),
        (
            "script-symbols",
            include_bytes!("../assets/fonts/NotoSansSymbols2-Regular.ttf"),
        ),
    ];
    for (name, bytes) in scripts {
        fonts.font_data.insert(
            name.to_string(),
            std::sync::Arc::new(egui::FontData::from_static(bytes)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push(name.to_string());
        }
    }
    let mut added = 0usize;
    for path in candidates {
        if added >= 2 {
            break;
        }
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let name = format!("i18n-fallback-{added}");
        fonts.font_data.insert(
            name.clone(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push(name.clone());
        }
        added += 1;
    }
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_catalogs_align_with_english() {
        let en = parse_catalog(EN_JSON);
        assert!(en.len() > 1800);
        for json in [RU_JSON, ZH_JSON, ES_JSON, FR_JSON, AR_JSON] {
            let list = parse_catalog(json);
            assert_eq!(list.len(), en.len());
            assert!(list.iter().any(|s| !s.is_empty()));
        }
    }

    #[test]
    fn known_labels_translate_and_unknown_labels_pass_through() {
        let cat = catalogs();
        let idx = cat.maps[Locale::Ru.index()]
            .get("PaulStretch")
            .expect("PaulStretch is in the catalog");
        assert!(!idx.is_empty());
        assert_eq!(translate(Locale::En, "PaulStretch"), "PaulStretch");
        assert_eq!(
            translate(Locale::Zh, "Pattern"),
            cat.maps[Locale::Zh.index()]["Pattern"]
        );
        assert_eq!(translate(Locale::Fr, "not a real label"), "not a real label");
        // Case and punctuation variants resolve to the catalogue entry.
        assert_eq!(
            translate(Locale::Ru, "EDIT"),
            cat.maps[Locale::Ru.index()]["Edit"]
        );
        assert_eq!(
            translate(Locale::Es, "Plugins..."),
            cat.maps[Locale::Es.index()]["Plugins…"]
        );
        assert_eq!(
            translate(Locale::Ru, "+ Add clip"),
            cat.maps[Locale::Ru.index()]["+ Add clip"]
        );
        // Every non-English locale has its own wording for the menu and the
        // PaulStretch panel's key labels.
        for locale in [Locale::Ru, Locale::Zh, Locale::Es, Locale::Fr, Locale::Ar] {
            for key in ["Language", "PaulStretch", "Spectral effects", "Free envelopes"] {
                let text = translate(locale, key);
                assert!(!text.is_empty(), "{locale:?} has no text for {key}");
                if key != "PaulStretch" {
                    assert_ne!(text, key, "{locale:?} left {key} in English");
                }
            }
        }
    }

    #[test]
    fn menu_labels_have_all_translations() {
        let keys = [
            "File", "Edit", "View", "Pattern", "Song", "Instrument", "Window", "Help",
            "About Daruma Rusty", "Services", "Hide", "Hide Others", "Show All", "Quit Daruma Rusty",
            "New", "Open…", "Save", "Save As…", "Close Window", "Undo", "Redo",
            "Cut", "Copy", "Paste", "Select All", "Clear Lane…", "Preferences…",
            "Piano Scroll", "Arranger", "Mixer", "Studio", "Start Screen", "Language",
            "Chordomat", "Chord Library…", "New Pattern", "Duplicate Pattern",
            "Add to Order", "Remove from Order", "Transpose Down an Octave",
            "Transpose Up an Octave", "Follow Playhead", "Loop Song", "Loop Pattern",
            "Modulation Matrix", "Plugin Parameters…", "Test Note", "Plugin Browser…",
            "Minimize", "Zoom", "Toggle Full Screen", "Bring All to Front", "Guide",
            "Tuning Editor…", "Scale Explorer…", "Snail Keys", "Piano Keys",
            "Euclidean Generator…", "PolyMetatron…",
        ];
        for locale in [Locale::Ru, Locale::Zh, Locale::Es, Locale::Fr, Locale::Ar] {
            let map = &catalogs().maps[locale.index()];
            for key in keys {
                assert!(
                    lookup(map, key).is_some(),
                    "{locale:?} has no menu translation for {key}"
                );
            }
        }
    }

    #[test]
    fn locale_codes_round_trip() {
        for locale in Locale::ALL {
            assert_eq!(Locale::from_code(locale.code()), Some(locale));
            assert!(!locale.label().is_empty());
        }
        assert_eq!(Locale::from_code("zh-Hans"), Some(Locale::Zh));
        assert_eq!(Locale::from_code("unknown"), None);
    }
}
