//! UI strings. `language = auto` follows the game language.

use std::sync::atomic::{AtomicI32, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
    De,
    It,
    Es,
    PtBr,
    PtPt,
    Ru,
    Pl,
    Ko,
    ZhTw,
    ZhCn,
    EsMx,
    Ja,
}

#[derive(Clone, Copy)]
pub struct Strings {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub footer: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    pub press_key: &'static str,
    pub unbound: &'static str,
    pub confirm: &'static str,
    pub enabled: &'static str,
    pub yaw: &'static str,
    pub pitch: &'static str,
    pub ads: &'static str,
    pub deadzone: &'static str,
    pub smoothing: &'static str,
    pub invert_x: &'static str,
    pub invert_y: &'static str,
    pub menu_key: &'static str,
    pub reset: &'static str,
    pub hint_enabled: &'static str,
    pub hint_yaw: &'static str,
    pub hint_pitch: &'static str,
    pub hint_ads: &'static str,
    pub hint_deadzone: &'static str,
    pub hint_smoothing: &'static str,
    pub hint_invert_x: &'static str,
    pub hint_invert_y: &'static str,
    pub hint_menu_key: &'static str,
    pub hint_reset: &'static str,
}

static GAME_LANG_ID: AtomicI32 = AtomicI32::new(-1);
static LOGGED_ID: AtomicI32 = AtomicI32::new(-2);

pub fn set_game_language_id(id: i32) {
    GAME_LANG_ID.store(id, Ordering::Relaxed);
    if LOGGED_ID.swap(id, Ordering::Relaxed) != id {
        crate::log::line(&format!("GyroAim: game language id={id} -> {}", current().code()));
    }
}

pub fn current() -> Lang {
    let setting = crate::config::language_setting();
    if let Some(lang) = Lang::from_code(&setting) {
        return lang;
    }
    let id = GAME_LANG_ID.load(Ordering::Relaxed);
    if id >= 0 {
        return Lang::from_game_id(id);
    }
    if let Ok(tag) = std::env::var("LARP_GAME_LANGUAGE") {
        if let Some(lang) = Lang::from_code(&tag) {
            return lang;
        }
    }
    Lang::En
}

pub fn strings() -> Strings {
    current().strings()
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
            Self::De => "de",
            Self::It => "it",
            Self::Es => "es",
            Self::PtBr => "pt-BR",
            Self::PtPt => "pt-PT",
            Self::Ru => "ru",
            Self::Pl => "pl",
            Self::Ko => "ko",
            Self::ZhTw => "zh-TW",
            Self::ZhCn => "zh-CN",
            Self::EsMx => "es-MX",
            Self::Ja => "ja",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        let n = code.trim().to_ascii_lowercase().replace('_', "-");
        if n.is_empty() || n == "auto" {
            return None;
        }
        Some(match n.as_str() {
            "en" | "en-us" | "american" => Self::En,
            "fr" | "fr-fr" | "french" => Self::Fr,
            "de" | "de-de" | "german" => Self::De,
            "it" | "it-it" | "italian" => Self::It,
            "es" | "es-es" | "spanish" => Self::Es,
            "es-mx" | "mexican" => Self::EsMx,
            "pt-br" | "pt" | "brazilian" => Self::PtBr,
            "pt-pt" => Self::PtPt,
            "ru" | "ru-ru" | "russian" => Self::Ru,
            "pl" | "pl-pl" | "polish" => Self::Pl,
            "ko" | "ko-kr" | "korean" => Self::Ko,
            "zh-tw" | "zh-hk" | "chinesetrad" => Self::ZhTw,
            "zh" | "zh-cn" | "chinesesimp" => Self::ZhCn,
            "ja" | "ja-jp" | "japanese" => Self::Ja,
            _ => return None,
        })
    }

    /// `LOCALIZATION::GET_CURRENT_LANGUAGE` on this build returns a language hash.
    /// Older RAGE ids 0-12 are accepted as well.
    pub fn from_game_id(id: i32) -> Self {
        match id {
            1 => return Self::Fr,
            2 => return Self::De,
            3 => return Self::It,
            4 => return Self::Es,
            5 => return Self::PtBr,
            6 => return Self::Pl,
            7 => return Self::Ru,
            8 => return Self::Ko,
            9 => return Self::ZhTw,
            10 => return Self::Ja,
            11 => return Self::EsMx,
            12 => return Self::ZhCn,
            0 => return Self::En,
            _ => {}
        }
        match id as u32 {
            0x0865_9ED8 | 0x742D_DC13 | 0xE6ED_6ABD => Self::En, // en, en-US, american
            0xAA17_6149 | 0xBFEA_B481 | 0xE112_CDA9 => Self::Fr,
            0x64CB_58DA | 0x2FCD_635A | 0x81EA_E46E => Self::De,
            0x16E0_B732 | 0x7C71_7A3D | 0x85F5_7482 => Self::It,
            0xC15B_10C4 | 0x4500_CA9A | 0x5B7C_F369 => Self::Es,
            0xA394_48F0 | 0x79A3_D40B => Self::EsMx,
            0xBCC4_F740 | 0x6FCD_F60B | 0x9C65_EF2B => Self::PtBr,
            0xCA77_5CAC => Self::PtPt,
            0xCF07_9985 | 0xCC6E_55BC | 0x89E7_5E52 => Self::Ru,
            0x0FFE_1DB5 | 0x659E_0E4E | 0x696D_7DC1 => Self::Pl,
            0x05EB_1317 | 0x2550_4CE8 | 0x1958_CCE3 => Self::Ko,
            0xC74B_7D3D | 0x341D_1DC5 => Self::ZhTw,
            0xFD3F_6CF4 | 0x137F_A7AC | 0xA55E_F860 => Self::ZhCn,
            0x8CC4_21EB | 0x6B11_CE27 | 0xD35B_B5BA => Self::Ja,
            _ => Self::En,
        }
    }

    pub fn strings(self) -> Strings {
        match self {
            Self::En => EN,
            Self::Fr => FR,
            Self::De => DE,
            Self::It => IT,
            Self::Es | Self::EsMx => ES,
            Self::PtBr | Self::PtPt => PT,
            Self::Ru => RU,
            Self::Pl => PL,
            Self::Ko => KO,
            Self::ZhTw => ZH_TW,
            Self::ZhCn => ZH_CN,
            Self::Ja => JA,
        }
    }
}

const EN: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "Hold L2 on foot. The right stick still turns the camera.",
    footer: "Up / Down select     Left / Right change     Cross / Enter confirm     Circle / Esc back",
    on: "On",
    off: "Off",
    press_key: "Press a key",
    unbound: "None",
    confirm: "Cross / Enter",
    enabled: "Gyro aiming",
    yaw: "Left / right speed",
    pitch: "Up / down speed",
    ads: "L2 press to aim",
    deadzone: "Ignore small shakes",
    smoothing: "Aim smoothing",
    invert_x: "Invert left / right",
    invert_y: "Invert up / down",
    menu_key: "Menu key",
    reset: "Restore defaults",
    hint_enabled: "Turns gyro aiming on or off.",
    hint_yaw: "Whole numbers from 0 to 100. Higher turns the camera faster left and right.",
    hint_pitch: "Whole numbers from 0 to 100. Higher looks up and down faster.",
    hint_ads: "How far L2 must be held before gyro aiming starts.",
    hint_deadzone: "Hides tiny hand tremors so the aim does not jitter.",
    hint_smoothing: "Higher values make the camera follow the pad more slowly.",
    hint_invert_x: "On: rotate the pad right to look left.",
    hint_invert_y: "On: tilt the pad up to look down.",
    hint_menu_key: "Opens this page. Cross / Enter, then press a new key. Esc cancels.",
    hint_reset: "Puts every Gyro Aim setting back to the default.",
};

const RU: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "Зажмите L2 пешком. Правый стик по-прежнему поворачивает камеру.",
    footer: "Вверх / вниз выбор     Влево / вправо изменить     Cross / Enter OK     Circle / Esc назад",
    on: "Вкл",
    off: "Выкл",
    press_key: "Нажмите клавишу",
    unbound: "Нет",
    confirm: "Cross / Enter",
    enabled: "Гироприцел",
    yaw: "Скорость влево / вправо",
    pitch: "Скорость вверх / вниз",
    ads: "Нажатие L2",
    deadzone: "Не учитывать дрожание",
    smoothing: "Сглаживание",
    invert_x: "Инверсия влево / вправо",
    invert_y: "Инверсия вверх / вниз",
    menu_key: "Клавиша меню",
    reset: "Сбросить настройки",
    hint_enabled: "Включает или выключает гироприцел.",
    hint_yaw: "Целые числа от 0 до 100. Чем выше, тем быстрее камера влево и вправо.",
    hint_pitch: "Целые числа от 0 до 100. Чем выше, тем быстрее взгляд вверх и вниз.",
    hint_ads: "Насколько нужно зажать L2, чтобы включился гироприцел.",
    hint_deadzone: "Скрывает мелкое дрожание рук, чтобы прицел не дёргался.",
    hint_smoothing: "Чем выше значение, тем плавнее камера следует за геймпадом.",
    hint_invert_x: "Вкл: поворот геймпада вправо смотрит влево.",
    hint_invert_y: "Вкл: наклон геймпада вверх смотрит вниз.",
    hint_menu_key: "Открывает эту страницу. Cross / Enter, затем новая клавиша. Esc отменяет.",
    hint_reset: "Возвращает все настройки Gyro Aim к значениям по умолчанию.",
};

const FR: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "Maintenez L2 à pied. Le stick droit tourne toujours la caméra.",
    footer: "Haut / Bas choisir     Gauche / Droite régler     Croix / Entrée OK     Rond / Esc retour",
    on: "Oui",
    off: "Non",
    press_key: "Appuyez sur une touche",
    unbound: "Aucune",
    confirm: "Croix / Entrée",
    enabled: "Visée gyro",
    yaw: "Vitesse gauche / droite",
    pitch: "Vitesse haut / bas",
    ads: "Pression L2",
    deadzone: "Ignorer les tremblements",
    smoothing: "Lissage",
    invert_x: "Inverser gauche / droite",
    invert_y: "Inverser haut / bas",
    menu_key: "Touche du menu",
    reset: "Rétablir les défauts",
    hint_enabled: "Active ou désactive la visée gyroscopique.",
    hint_yaw: "Nombres entiers de 0 à 100. Plus haut tourne plus vite à gauche et à droite.",
    hint_pitch: "Nombres entiers de 0 à 100. Plus haut regarde plus vite en haut et en bas.",
    hint_ads: "Course de L2 nécessaire pour activer la visée gyro.",
    hint_deadzone: "Ignore les petits tremblements pour stabiliser la visée.",
    hint_smoothing: "Plus haut, la caméra suit la manette plus lentement.",
    hint_invert_x: "Oui: tourner la manette à droite regarde à gauche.",
    hint_invert_y: "Oui: incliner la manette vers le haut regarde vers le bas.",
    hint_menu_key: "Ouvre cette page. Croix / Entrée, puis une nouvelle touche. Esc annule.",
    hint_reset: "Remet tous les réglages Gyro Aim par défaut.",
};

const DE: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "L2 zu Fuß halten. Der rechte Stick dreht die Kamera weiter.",
    footer: "Hoch / Runter wählen     Links / Rechts ändern     Kreuz / Enter OK     Kreis / Esc zurück",
    on: "Ein",
    off: "Aus",
    press_key: "Taste drücken",
    unbound: "Keine",
    confirm: "Kreuz / Enter",
    enabled: "Gyro-Zielen",
    yaw: "Tempo links / rechts",
    pitch: "Tempo hoch / runter",
    ads: "L2-Druck",
    deadzone: "Zittern ignorieren",
    smoothing: "Glättung",
    invert_x: "Invert links / rechts",
    invert_y: "Invert hoch / runter",
    menu_key: "Menü-Taste",
    reset: "Standardwerte",
    hint_enabled: "Schaltet das Gyro-Zielen ein oder aus.",
    hint_yaw: "Ganze Zahlen von 0 bis 100. Höher dreht die Kamera schneller.",
    hint_pitch: "Ganze Zahlen von 0 bis 100. Höher schaut schneller hoch und runter.",
    hint_ads: "Wie weit L2 gedrückt sein muss, bevor Gyro-Zielen startet.",
    hint_deadzone: "Blendet kleines Handzittern aus, damit das Ziel ruhig bleibt.",
    hint_smoothing: "Höhere Werte lassen die Kamera dem Pad langsamer folgen.",
    hint_invert_x: "Ein: Pad nach rechts drehen schaut nach links.",
    hint_invert_y: "Ein: Pad nach oben kippen schaut nach unten.",
    hint_menu_key: "Öffnet diese Seite. Kreuz / Enter, dann neue Taste. Esc bricht ab.",
    hint_reset: "Setzt alle Gyro-Aim-Werte auf Standard zurück.",
};

const IT: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "Tieni L2 a piedi. Lo stick destro gira ancora la camera.",
    footer: "Su / Giù scegli     Sinistra / Destra cambia     Croce / Invio OK     Cerchio / Esc indietro",
    on: "On",
    off: "Off",
    press_key: "Premi un tasto",
    unbound: "Nessuno",
    confirm: "Croce / Invio",
    enabled: "Mira giroscopio",
    yaw: "Velocità sinistra / destra",
    pitch: "Velocità su / giù",
    ads: "Pressione L2",
    deadzone: "Ignora tremolio",
    smoothing: "Smussatura",
    invert_x: "Invert sinistra / destra",
    invert_y: "Invert su / giù",
    menu_key: "Tasto menu",
    reset: "Ripristina predefiniti",
    hint_enabled: "Attiva o disattiva la mira con il giroscopio.",
    hint_yaw: "Numeri interi da 0 a 100. Più alto gira più veloce a sinistra e destra.",
    hint_pitch: "Numeri interi da 0 a 100. Più alto guarda più veloce su e giù.",
    hint_ads: "Quanto tenere L2 prima che parta la mira giroscopica.",
    hint_deadzone: "Nasconde i piccoli tremori cosi la mira non trema.",
    hint_smoothing: "Valori più alti fanno seguire la camera più lentamente.",
    hint_invert_x: "On: ruotare il pad a destra guarda a sinistra.",
    hint_invert_y: "On: inclinare il pad in su guarda in giù.",
    hint_menu_key: "Apre questa pagina. Croce / Invio, poi un nuovo tasto. Esc annulla.",
    hint_reset: "Riporta ogni impostazione Gyro Aim al valore predefinito.",
};

const ES: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "Mantén L2 a pie. El stick derecho sigue girando la cámara.",
    footer: "Arriba / Abajo elegir     Izquierda / Derecha cambiar     Cruz / Enter OK     Circulo / Esc atras",
    on: "Si",
    off: "No",
    press_key: "Pulsa una tecla",
    unbound: "Ninguna",
    confirm: "Cruz / Enter",
    enabled: "Apuntado giro",
    yaw: "Velocidad izquierda / derecha",
    pitch: "Velocidad arriba / abajo",
    ads: "Pulsacion L2",
    deadzone: "Ignorar temblor",
    smoothing: "Suavizado",
    invert_x: "Invert izquierda / derecha",
    invert_y: "Invert arriba / abajo",
    menu_key: "Tecla del menu",
    reset: "Restablecer valores",
    hint_enabled: "Activa o desactiva el apuntado con giroscopio.",
    hint_yaw: "Números enteros de 0 a 100. Más alto gira más rápido a izquierda y derecha.",
    hint_pitch: "Números enteros de 0 a 100. Más alto mira más rápido arriba y abajo.",
    hint_ads: "Cuanto hay que pulsar L2 para empezar el apuntado giro.",
    hint_deadzone: "Oculta el temblor fino para que la mira no vibre.",
    hint_smoothing: "Valores más altos hacen que la cámara siga el mando más despacio.",
    hint_invert_x: "Si: girar el mando a la derecha mira a la izquierda.",
    hint_invert_y: "Si: inclinar el mando hacia arriba mira hacia abajo.",
    hint_menu_key: "Abre esta pagina. Cruz / Enter y luego una tecla nueva. Esc cancela.",
    hint_reset: "Devuelve todos los ajustes de Gyro Aim al valor predeterminado.",
};

const PT: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "Segure L2 a pé. O analógico direito ainda gira a câmera.",
    footer: "Cima / Baixo escolher     Esquerda / Direita mudar     Cruz / Enter OK     Circulo / Esc voltar",
    on: "Ligado",
    off: "Desligado",
    press_key: "Pressione uma tecla",
    unbound: "Nenhuma",
    confirm: "Cruz / Enter",
    enabled: "Mira giroscopio",
    yaw: "Velocidade esquerda / direita",
    pitch: "Velocidade cima / baixo",
    ads: "Pressao L2",
    deadzone: "Ignorar tremor",
    smoothing: "Suavização",
    invert_x: "Invert esquerda / direita",
    invert_y: "Invert cima / baixo",
    menu_key: "Tecla do menu",
    reset: "Restaurar padroes",
    hint_enabled: "Liga ou desliga a mira com giroscópio.",
    hint_yaw: "Números inteiros de 0 a 100. Mais alto gira mais rápido.",
    hint_pitch: "Números inteiros de 0 a 100. Mais alto olha mais rápido cima e baixo.",
    hint_ads: "Quanto L2 precisa ser pressionado para a mira giro comecar.",
    hint_deadzone: "Esconde tremores leves para a mira nao tremer.",
    hint_smoothing: "Valores maiores fazem a câmera seguir o controle mais devagar.",
    hint_invert_x: "Ligado: girar o controle a direita olha a esquerda.",
    hint_invert_y: "Ligado: inclinar o controle para cima olha para baixo.",
    hint_menu_key: "Abre esta pagina. Cruz / Enter e depois uma tecla nova. Esc cancela.",
    hint_reset: "Restaura todas as opcoes do Gyro Aim.",
};

const PL: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "Przytrzymaj L2 pieszo. Prawy analog nadal obraca kamerę.",
    footer: "Gora / Dol wybor     Lewo / Prawo zmiana     Krzyzyk / Enter OK     Kolko / Esc wstecz",
    on: "Wł",
    off: "Wył",
    press_key: "Naciśnij klawisz",
    unbound: "Brak",
    confirm: "Krzyżyk / Enter",
    enabled: "Celowanie żyro",
    yaw: "Prędkość lewo / prawo",
    pitch: "Prędkość góra / dół",
    ads: "Nacisk L2",
    deadzone: "Ignoruj drzenie",
    smoothing: "Wygładzanie",
    invert_x: "Invert lewo / prawo",
    invert_y: "Invert góra / dół",
    menu_key: "Klawisz menu",
    reset: "Przywróć domyślne",
    hint_enabled: "Włącza lub wyłącza celowanie żyroskopem.",
    hint_yaw: "Liczby całkowite od 0 do 100. Wyżej obraca kamerę szybciej.",
    hint_pitch: "Liczby całkowite od 0 do 100. Wyżej patrzy szybciej w górę i w dół.",
    hint_ads: "Jak mocno trzeba wcisnąć L2, żeby ruszyło celowanie żyro.",
    hint_deadzone: "Ukrywa drobne drżenie rąk, żeby celownik nie skakał.",
    hint_smoothing: "Wyższe wartości sprawiają, że kamera wolniej śledzi pada.",
    hint_invert_x: "Wł: obrót pada w prawo patrzy w lewo.",
    hint_invert_y: "Wł: pochylenie pada w górę patrzy w dół.",
    hint_menu_key: "Otwiera tę stronę. Krzyżyk / Enter, potem nowy klawisz. Esc anuluje.",
    hint_reset: "Przywraca wszystkie ustawienia Gyro Aim.",
};

const KO: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "도보 상태에서 L2를 누르세요. 오른쪽 스틱은 계속 카메라를 돌립니다.",
    footer: "위 / 아래 선택     왼쪽 / 오른쪽 변경     Cross / Enter 확인     Circle / Esc 뒤로",
    on: "켜짐",
    off: "꺼짐",
    press_key: "키를 누르세요",
    unbound: "없음",
    confirm: "Cross / Enter",
    enabled: "자이로 조준",
    yaw: "좌 / 우 속도",
    pitch: "상 / 하 속도",
    ads: "L2 입력",
    deadzone: "작은 흔들림 무시",
    smoothing: "조준 보정",
    invert_x: "Invert 좌 / 우",
    invert_y: "Invert 상 / 하",
    menu_key: "메뉴 키",
    reset: "기본값 복원",
    hint_enabled: "자이로 조준을 켜거나 끕니다.",
    hint_yaw: "0에서 100까지의 정수입니다. 높을수록 좌우로 더 빨리 돕니다.",
    hint_pitch: "0에서 100까지의 정수입니다. 높을수록 상하로 더 빨리 봅니다.",
    hint_ads: "자이로 조준이 시작되기 전에 L2를 얼마나 눌러야 하는지입니다.",
    hint_deadzone: "작은 손떨림을 숨겨 조준이 흔들리지 않게 합니다.",
    hint_smoothing: "값이 높을수록 카메라가 패드를 더 천천히 따라갑니다.",
    hint_invert_x: "켜짐: 패드를 오른쪽으로 돌리면 왼쪽을 봅니다.",
    hint_invert_y: "켜짐: 패드를 위로 기울이면 아래를 봅니다.",
    hint_menu_key: "이 페이지를 엽니다. Cross / Enter 후 새 키를 누르세요. Esc는 취소입니다.",
    hint_reset: "모든 Gyro Aim 설정을 기본값으로 되돌립니다.",
};

const ZH_TW: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "步行時按住 L2。右搖桿仍可轉動鏡頭。",
    footer: "上 / 下 選擇     左 / 右 變更     Cross / Enter 確認     Circle / Esc 返回",
    on: "開",
    off: "關",
    press_key: "按下按鍵",
    unbound: "無",
    confirm: "Cross / Enter",
    enabled: "陀螺儀瞄準",
    yaw: "左 / 右速度",
    pitch: "上 / 下速度",
    ads: "L2 按壓",
    deadzone: "忽略細微晃動",
    smoothing: "瞄準平滑",
    invert_x: "Invert 左 / 右",
    invert_y: "Invert 上 / 下",
    menu_key: "選單按鍵",
    reset: "恢復預設",
    hint_enabled: "開啟或關閉陀螺儀瞄準。",
    hint_yaw: "0 到 100 的整數。數值越高，左右轉得越快。",
    hint_pitch: "0 到 100 的整數。數值越高，上下看得越快。",
    hint_ads: "陀螺儀瞄準開始前，L2 需要按到什麼程度。",
    hint_deadzone: "忽略細微手抖，避免準星晃動。",
    hint_smoothing: "數值越高，鏡頭跟隨手把越慢。",
    hint_invert_x: "開：向右轉動手把會向左看。",
    hint_invert_y: "開：向上傾斜手把會向下看。",
    hint_menu_key: "開啟此頁。Cross / Enter 後再按新鍵。Esc 取消。",
    hint_reset: "將所有 Gyro Aim 設定恢復為預設值。",
};

const JA: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "徒歩で L2 を押したまま。右スティックでもカメラは回せます。",
    footer: "上 / 下 選択     左 / 右 変更     Cross / Enter 決定     Circle / Esc 戻る",
    on: "オン",
    off: "オフ",
    press_key: "キーを押してください",
    unbound: "なし",
    confirm: "Cross / Enter",
    enabled: "ジャイロ照準",
    yaw: "左右の速度",
    pitch: "上下の速度",
    ads: "L2 の押し込み",
    deadzone: "小さな揺れを無視",
    smoothing: "照準のなめらかさ",
    invert_x: "Invert 左右",
    invert_y: "Invert 上下",
    menu_key: "メニューキー",
    reset: "初期値に戻す",
    hint_enabled: "ジャイロ照準のオン / オフ。",
    hint_yaw: "0 から 100 の整数。大きいほど左右に速く動きます。",
    hint_pitch: "0 から 100 の整数。大きいほど上下に速く動きます。",
    hint_ads: "ジャイロ照準が始まるまでに L2 をどれだけ押すか。",
    hint_deadzone: "小さな手ぶれを無視して照準を安定させます。",
    hint_smoothing: "値が大きいほどカメラがパッドにゆっくり追従します。",
    hint_invert_x: "オン: パッドを右に回すと左を向きます。",
    hint_invert_y: "オン: パッドを上に傾けると下を向きます。",
    hint_menu_key: "このページを開きます。Cross / Enter のあと新しいキー。Esc で取消。",
    hint_reset: "Gyro Aim の設定をすべて初期値に戻します。",
};

const ZH_CN: Strings = Strings {
    title: "Gyro Aim",
    subtitle: "步行时按住 L2。右摇杆仍可转动镜头。",
    footer: "上 / 下 选择     左 / 右 更改     Cross / Enter 确认     Circle / Esc 返回",
    on: "开",
    off: "关",
    press_key: "按下按键",
    unbound: "无",
    confirm: "Cross / Enter",
    enabled: "陀螺仪瞄准",
    yaw: "左 / 右速度",
    pitch: "上 / 下速度",
    ads: "L2 按压",
    deadzone: "忽略细微晃动",
    smoothing: "瞄准平滑",
    invert_x: "Invert 左 / 右",
    invert_y: "Invert 上 / 下",
    menu_key: "菜单按键",
    reset: "恢复默认",
    hint_enabled: "开启或关闭陀螺仪瞄准。",
    hint_yaw: "0 到 100 的整数。数值越高，左右转得越快。",
    hint_pitch: "0 到 100 的整数。数值越高，上下看得越快。",
    hint_ads: "陀螺仪瞄准开始前，L2 需要按到什么程度。",
    hint_deadzone: "忽略细微手抖，避免准星晃动。",
    hint_smoothing: "数值越高，镜头跟随手柄越慢。",
    hint_invert_x: "开：向右转动手柄会向左看。",
    hint_invert_y: "开：向上倾斜手柄会向下看。",
    hint_menu_key: "打开此页。Cross / Enter 后再按新键。Esc 取消。",
    hint_reset: "将所有 Gyro Aim 设置恢复为默认值。",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_is_not_a_forced_language() {
        assert!(Lang::from_code("auto").is_none());
        assert_eq!(Lang::from_code("ru-RU"), Some(Lang::Ru));
        assert_eq!(Lang::from_game_id(7), Lang::Ru);
        assert_eq!(Lang::from_game_id(0), Lang::En);
        assert_eq!(Lang::from_game_id(0x0865_9ED8u32 as i32), Lang::En);
        assert_eq!(Lang::from_game_id(0xCF07_9985u32 as i32), Lang::Ru);
        assert_eq!(Lang::from_game_id(0xCC6E_55BCu32 as i32), Lang::Ru);
        assert_eq!(Lang::from_code("ja-JP"), Some(Lang::Ja));
    }
}
