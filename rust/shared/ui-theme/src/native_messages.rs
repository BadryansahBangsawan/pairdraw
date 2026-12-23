//! The texts only the native app has, in every language it offers. They are read next to
//! [`LOCALE_MESSAGES`](crate::locales_data::LOCALE_MESSAGES), under the namespace [`NAMESPACE`].
//! A text the web catalog already has is taken from there. New ones go at the end.

use crate::locale::TRANSLATED_LOCALES;
use crate::messages::Translation;

/// The namespace these texts are asked for with.
pub const NAMESPACE: &str = "native";

/// One text: `{name}` slots stay in every language.
pub struct NativeMessage {
    pub key: &'static str,
    pub english: &'static str,
    /// One text for each of [`TRANSLATED_LOCALES`].
    pub translations: [Translation; TRANSLATED_LOCALES.len()],
}

/// The message `key`, when the native app has one of its own.
pub fn native_message(key: &str) -> Option<&'static NativeMessage> {
    NATIVE_MESSAGES.iter().find(|message| message.key == key)
}

impl NativeMessage {
    /// The text in `locale`, one of [`TRANSLATED_LOCALES`].
    pub fn translation(&self, locale: &str) -> Option<&Translation> {
        let at = TRANSLATED_LOCALES.iter().position(|code| *code == locale)?;
        Some(&self.translations[at])
    }
}

const fn text(
    key: &'static str,
    english: &'static str,
    [de, es, fr, id, it, ja, pl, ru, zh]: [&'static str; TRANSLATED_LOCALES.len()],
) -> NativeMessage {
    NativeMessage {
        key,
        english,
        translations: [
            Translation::Text(de),
            Translation::Text(es),
            Translation::Text(fr),
            Translation::Text(id),
            Translation::Text(it),
            Translation::Text(ja),
            Translation::Text(pl),
            Translation::Text(ru),
            Translation::Text(zh),
        ],
    }
}

/// A text for `{count}` things, with its form for one and for more; `english` is the latter.
const fn counted(
    key: &'static str,
    english: &'static str,
    [de, es, fr, id, it, ja, pl, ru, zh]: [Forms; TRANSLATED_LOCALES.len()],
) -> NativeMessage {
    NativeMessage {
        key,
        english,
        translations: [
            Translation::Plural(de),
            Translation::Plural(es),
            Translation::Plural(fr),
            Translation::Plural(id),
            Translation::Plural(it),
            Translation::Plural(ja),
            Translation::Plural(pl),
            Translation::Plural(ru),
            Translation::Plural(zh),
        ],
    }
}

type Forms = &'static [(&'static str, &'static str)];

#[rustfmt::skip]
pub const NATIVE_MESSAGES: &[NativeMessage] = &[
    // Settings: the pages.
    text("pageLook", "Look and language", ["Aussehen und Sprache", "Aspecto e idioma", "Apparence et langue", "Tampilan dan bahasa", "Aspetto e lingua", "外観と言語", "Wygląd i język", "Вид и язык", "外观和语言"]),
    text("pageCanvas", "Canvas", ["Arbeitsfläche", "Lienzo", "Canevas", "Kanvas", "Area di lavoro", "キャンバス", "Obszar roboczy", "Холст", "画布"]),
    text("pageShortcuts", "Shortcuts", ["Tastenkürzel", "Atajos", "Raccourcis", "Pintasan", "Scorciatoie", "ショートカット", "Skróty", "Сочетания клавиш", "快捷键"]),
    text("pageFiles", "Files and recovery", ["Dateien und Rettung", "Archivos y recuperación", "Fichiers et récupération", "File dan pemulihan", "File e recupero", "ファイルと復元", "Pliki i odzyskiwanie", "Файлы и копии", "文件和恢复"]),
    text("pageImages", "Images", ["Bilder", "Imágenes", "Images", "Gambar", "Immagini", "画像", "Obrazy", "Изображения", "图片"]),
    text("pageAssistants", "AI assistants", ["KI-Assistenten", "Asistentes de IA", "Assistants IA", "Asisten AI", "Assistenti IA", "AIアシスタント", "Asystenci AI", "ИИ-помощники", "AI 助手"]),
    text("pageLog", "Problem log", ["Problemprotokoll", "Registro de problemas", "Journal des problèmes", "Catatan masalah", "Registro dei problemi", "問題の記録", "Dziennik problemów", "Журнал проблем", "问题日志"]),
    text("searchSettings", "Search settings", ["Einstellungen suchen", "Buscar ajustes", "Rechercher", "Cari pengaturan", "Cerca impostazioni", "設定を検索", "Szukaj ustawień", "Поиск настроек", "搜索设置"]),
    text("noSetting", "No setting called “{query}”", ["Keine Einstellung namens „{query}“", "No hay ningún ajuste llamado «{query}»", "Aucun réglage nommé « {query} »", "Tidak ada pengaturan bernama “{query}”", "Nessuna impostazione chiamata “{query}”", "「{query}」という設定はありません", "Brak ustawienia „{query}”", "Нет настройки «{query}»", "没有名为“{query}”的设置"]),
    text("clearSearch", "Clear search", ["Suche löschen", "Borrar búsqueda", "Effacer la recherche", "Hapus pencarian", "Cancella ricerca", "検索をクリア", "Wyczyść wyszukiwanie", "Очистить поиск", "清除搜索"]),
    // Look and language.
    text("appLanguage", "App language", ["Sprache der App", "Idioma de la app", "Langue de l’app", "Bahasa aplikasi", "Lingua dell’app", "アプリの言語", "Język aplikacji", "Язык приложения", "应用语言"]),
    text("look", "Look", ["Aussehen", "Aspecto", "Apparence", "Tampilan", "Aspetto", "外観", "Wygląd", "Вид", "外观"]),
    text("themeSystem", "System", ["System", "Sistema", "Système", "Sistem", "Sistema", "システム", "System", "Система", "系统"]),
    text("sameAsDevice", "Same as {device}", ["Wie {device}", "Igual que {device}", "Comme {device}", "Sama seperti {device}", "Come {device}", "{device}と同じ", "Tak jak {device}", "Как на {device}", "与 {device} 相同"]),
    // Canvas.
    text("snapping", "Snapping", ["Einrasten", "Ajuste automático", "Magnétisme", "Penempelan", "Aggancio", "スナップ", "Przyciąganie", "Привязка", "吸附"]),
    text("pauseSnapping", "hold to pause snapping", ["gedrückt halten, um nicht einzurasten", "mantén pulsada para pausar el ajuste", "maintenir pour suspendre le magnétisme", "tahan untuk menjeda penempelan", "tieni premuto per sospendere l’aggancio", "を押している間はスナップしない", "przytrzymaj, aby wstrzymać przyciąganie", "удерживайте, чтобы отключить привязку", "按住可暂停吸附"]),
    text("snapObjects", "Snap to other layers", ["An anderen Ebenen einrasten", "Ajustar a otras capas", "Aligner sur les autres calques", "Tempelkan ke layer lain", "Aggancia ad altri livelli", "ほかのレイヤーにスナップ", "Przyciągaj do innych warstw", "Привязка к другим слоям", "吸附到其他图层"]),
    text("snapGeometry", "Snap points to other points in a path", ["Punkte an anderen Punkten im Pfad einrasten", "Ajustar puntos a otros puntos del trazado", "Aligner les points sur les autres points du tracé", "Tempelkan titik ke titik lain di path", "Aggancia i punti ad altri punti del tracciato", "ポイントをパスのほかのポイントにスナップ", "Przyciągaj punkty do innych punktów ścieżki", "Привязка точек к другим точкам контура", "将点吸附到路径中的其他点"]),
    text("snapPixels", "Snap to whole pixels", ["An ganzen Pixeln einrasten", "Ajustar a píxeles enteros", "Aligner sur les pixels entiers", "Tempelkan ke piksel utuh", "Aggancia ai pixel interi", "整数ピクセルにスナップ", "Przyciągaj do pełnych pikseli", "Привязка к целым пикселям", "吸附到整数像素"]),
    text("snapHalfPixels", "Also allow half pixels", ["Auch halbe Pixel erlauben", "Permitir también medios píxeles", "Autoriser aussi les demi-pixels", "Izinkan juga setengah piksel", "Consenti anche i mezzi pixel", "半ピクセルも許可", "Zezwalaj też na pół piksela", "Разрешать и половины пикселя", "也允许半像素"]),
    text("showPixelGrid", "Show the pixel grid when zoomed in", ["Pixelraster beim Heranzoomen zeigen", "Mostrar la cuadrícula de píxeles al acercar", "Afficher la grille de pixels en zoomant", "Tampilkan kisi piksel saat diperbesar", "Mostra la griglia dei pixel ingrandendo", "拡大時にピクセルグリッドを表示", "Pokazuj siatkę pikseli po powiększeniu", "Показывать пиксельную сетку при увеличении", "放大时显示像素网格"]),
    text("arrowKeys", "Arrow keys", ["Pfeiltasten", "Teclas de flecha", "Touches fléchées", "Tombol panah", "Tasti freccia", "矢印キー", "Klawisze strzałek", "Клавиши со стрелками", "方向键"]),
    text("nudgeSmall", "One press moves a layer by", ["Ein Druck verschiebt eine Ebene um", "Cada pulsación mueve una capa", "Une pression déplace un calque de", "Sekali tekan menggeser layer sejauh", "Ogni pressione sposta un livello di", "1回押すごとのレイヤーの移動量", "Jedno naciśnięcie przesuwa warstwę o", "Одно нажатие сдвигает слой на", "每按一次移动图层"]),
    text("nudgeLarge", "With Shift held", ["Mit gedrückter Umschalttaste", "Con Mayús pulsada", "Avec Maj enfoncée", "Sambil menahan Shift", "Tenendo premuto Maiusc", "Shiftを押しながら", "Z przytrzymanym Shiftem", "С нажатой клавишей Shift", "按住 Shift 时"]),
    text("pixels", "{count} px", ["{count} px", "{count} px", "{count} px", "{count} px", "{count} px", "{count} px", "{count} px", "{count} px", "{count} px"]),
    text("speed", "Speed", ["Geschwindigkeit", "Velocidad", "Vitesse", "Kecepatan", "Velocità", "速度", "Szybkość", "Скорость", "速度"]),
    text("wheelZoom", "Scroll wheel zooms without {key}", ["Mausrad zoomt ohne {key}", "La rueda hace zoom sin {key}", "La molette zoome sans {key}", "Roda gulir memperbesar tanpa {key}", "La rotellina ingrandisce senza {key}", "{key}なしでホイールでズーム", "Kółko myszy powiększa bez {key}", "Колёсико меняет масштаб без {key}", "无需 {key} 即可用滚轮缩放"]),
    text("reverseZoom", "Reverse direction", ["Richtung umkehren", "Invertir la dirección", "Inverser le sens", "Balik arah", "Inverti la direzione", "方向を反転", "Odwróć kierunek", "Обратное направление", "反转方向"]),
    text("dragToReorder", "Drag to reorder", ["Zum Umordnen ziehen", "Arrastra para reordenar", "Glisser pour réorganiser", "Seret untuk mengurutkan", "Trascina per riordinare", "ドラッグで並べ替え", "Przeciągnij, aby zmienić kolejność", "Перетащите, чтобы изменить порядок", "拖动以重新排序"]),
    // Files and recovery.
    text("saving", "Saving", ["Speichern", "Guardado", "Enregistrement", "Penyimpanan", "Salvataggio", "保存", "Zapisywanie", "Сохранение", "保存"]),
    text("autosave", "Save changes automatically", ["Änderungen automatisch sichern", "Guardar los cambios automáticamente", "Enregistrer automatiquement les modifications", "Simpan perubahan otomatis", "Salva le modifiche automaticamente", "変更を自動で保存", "Automatycznie zapisuj zmiany", "Сохранять изменения автоматически", "自动保存更改"]),
    text("autosaveDetail", "Only files you have saved once", ["Nur Dateien, die du schon einmal gesichert hast", "Solo los archivos que ya guardaste una vez", "Seulement les fichiers déjà enregistrés une fois", "Hanya file yang sudah pernah disimpan", "Solo i file che hai già salvato una volta", "一度保存したファイルのみ", "Tylko pliki zapisane już wcześniej", "Только файлы, которые вы уже сохраняли", "仅限已保存过的文件"]),
    text("recoveryCopy", "Keep a recovery copy of unsaved work", ["Rettungskopie ungesicherter Arbeit behalten", "Guardar una copia de recuperación del trabajo sin guardar", "Garder une copie de secours du travail non enregistré", "Simpan salinan pemulihan untuk pekerjaan yang belum disimpan", "Conserva una copia di recupero del lavoro non salvato", "未保存の作業の復元用コピーを残す", "Zachowuj kopię odzyskiwania niezapisanej pracy", "Хранить копию несохранённой работы", "为未保存的工作保留恢复副本"]),
    text("recentLimit", "Files shown in Recents", ["Dateien unter „Zuletzt verwendet“", "Archivos en Recientes", "Fichiers dans Récents", "File yang tampil di Terbaru", "File in Recenti", "「最近」に表示するファイル数", "Pliki w Ostatnich", "Файлы в «Недавних»", "“最近”中显示的文件"]),
    // Fonts.
    text("onlineFonts", "Online fonts", ["Online-Schriften", "Fuentes en línea", "Polices en ligne", "Font online", "Font online", "オンラインフォント", "Czcionki online", "Шрифты из сети", "在线字体"]),
    text("downloadFonts", "Download missing fonts", ["Fehlende Schriften laden", "Descargar las fuentes que faltan", "Télécharger les polices manquantes", "Unduh font yang belum ada", "Scarica i font mancanti", "足りないフォントをダウンロード", "Pobieraj brakujące czcionki", "Загружать недостающие шрифты", "下载缺少的字体"]),
    text("downloadFrom", "Download from", ["Laden von", "Descargar de", "Télécharger depuis", "Unduh dari", "Scarica da", "ダウンロード元", "Pobieraj z", "Источники загрузки", "下载来源"]),
    // Images.
    text("stockPhotos", "Free stock photos", ["Kostenlose Stockfotos", "Fotos de archivo gratuitas", "Photos libres gratuites", "Foto stok gratis", "Foto stock gratuite", "無料のストックフォト", "Darmowe zdjęcia stockowe", "Бесплатные стоковые фото", "免费图库照片"]),
    text("imageTools", "Image tools, paid with your own key", ["Bildwerkzeuge, bezahlt mit deinem Schlüssel", "Herramientas de imagen, pagadas con tu clave", "Outils d’image, payés avec votre clé", "Alat gambar, dibayar dengan kunci Anda sendiri", "Strumenti per immagini, pagati con la tua chiave", "画像ツール（自分のキーで支払い）", "Narzędzia obrazów, opłacane Twoim kluczem", "Инструменты для изображений, оплата по вашему ключу", "图片工具，使用您自己的密钥付费"]),
    text("imageToVector", "Convert image to vector", ["Bild in Vektor umwandeln", "Convertir imagen en vector", "Convertir l’image en vecteur", "Ubah gambar menjadi vektor", "Converti immagine in vettoriale", "画像をベクターに変換", "Przekształć obraz w wektor", "Преобразовать изображение в вектор", "将图片转换为矢量"]),
    text("createImages", "Create and edit images", ["Bilder erstellen und bearbeiten", "Crear y editar imágenes", "Créer et modifier des images", "Buat dan edit gambar", "Crea e modifica immagini", "画像の作成と編集", "Twórz i edytuj obrazy", "Создание и правка изображений", "创建和编辑图片"]),
    text("addKey", "Add key", ["Schlüssel hinzufügen", "Añadir clave", "Ajouter une clé", "Tambah kunci", "Aggiungi chiave", "キーを追加", "Dodaj klucz", "Добавить ключ", "添加密钥"]),
    text("service", "Service", ["Dienst", "Servicio", "Service", "Layanan", "Servizio", "サービス", "Usługa", "Сервис", "服务"]),
    text("key", "Key", ["Schlüssel", "Clave", "Clé", "Kunci", "Chiave", "キー", "Klucz", "Ключ", "密钥"]),
    text("showKey", "Show key", ["Schlüssel zeigen", "Mostrar clave", "Afficher la clé", "Tampilkan kunci", "Mostra chiave", "キーを表示", "Pokaż klucz", "Показать ключ", "显示密钥"]),
    text("hideKey", "Hide key", ["Schlüssel verbergen", "Ocultar clave", "Masquer la clé", "Sembunyikan kunci", "Nascondi chiave", "キーを隠す", "Ukryj klucz", "Скрыть ключ", "隐藏密钥"]),
    text("removeKey", "Remove key", ["Schlüssel entfernen", "Quitar clave", "Supprimer la clé", "Hapus kunci", "Rimuovi chiave", "キーを削除", "Usuń klucz", "Удалить ключ", "移除密钥"]),
    text("testAndSave", "Test and save", ["Testen und sichern", "Probar y guardar", "Tester et enregistrer", "Uji dan simpan", "Verifica e salva", "テストして保存", "Sprawdź i zapisz", "Проверить и сохранить", "测试并保存"]),
    text("keyNeeded", "Enter a key first.", ["Gib zuerst einen Schlüssel ein.", "Introduce primero una clave.", "Saisissez d’abord une clé.", "Masukkan kunci dulu.", "Inserisci prima una chiave.", "先にキーを入力してください。", "Najpierw wpisz klucz.", "Сначала введите ключ.", "请先输入密钥。"]),
    // AI assistants.
    text("assistantsReady", "Ready for AI assistants", ["Bereit für KI-Assistenten", "Listo para asistentes de IA", "Prêt pour les assistants IA", "Siap untuk asisten AI", "Pronto per gli assistenti IA", "AIアシスタントを利用できます", "Gotowe dla asystentów AI", "Готово для ИИ-помощников", "已可供 AI 助手使用"]),
    text("assistantsOff", "AI assistants are off", ["KI-Assistenten sind aus", "Los asistentes de IA están desactivados", "Les assistants IA sont désactivés", "Asisten AI nonaktif", "Gli assistenti IA sono disattivati", "AIアシスタントはオフです", "Asystenci AI są wyłączeni", "ИИ-помощники выключены", "AI 助手已关闭"]),
    text("assistantsRunning", "Running on this {device}", ["Läuft auf diesem {device}", "En ejecución en este {device}", "Actif sur ce {device}", "Berjalan di {device} ini", "In esecuzione su questo {device}", "この{device}で動作中", "Działa na tym komputerze ({device})", "Работает на этом {device}", "正在此 {device} 上运行"]),
    text("assistantsStarting", "Starting…", ["Wird gestartet …", "Iniciando…", "Démarrage…", "Memulai…", "Avvio…", "起動中…", "Uruchamianie…", "Запуск…", "正在启动…"]),
    text("start", "Start", ["Starten", "Iniciar", "Démarrer", "Mulai", "Avvia", "開始", "Uruchom", "Запустить", "启动"]),
    text("restart", "Restart", ["Neu starten", "Reiniciar", "Redémarrer", "Mulai ulang", "Riavvia", "再起動", "Uruchom ponownie", "Перезапустить", "重新启动"]),
    text("usePairdrawFrom", "Use Pairdraw from", ["Pairdraw verwenden mit", "Usar Pairdraw desde", "Utiliser Pairdraw depuis", "Gunakan Pairdraw dari", "Usa Pairdraw da", "Pairdrawを使うアプリ", "Używaj Pairdraw w", "Использовать Pairdraw из", "在这些应用中使用 Pairdraw"]),
    text("noAssistants", "No assistants found on this {device}", ["Keine Assistenten auf diesem {device} gefunden", "No se encontraron asistentes en este {device}", "Aucun assistant trouvé sur ce {device}", "Tidak ada asisten di {device} ini", "Nessun assistente trovato su questo {device}", "この{device}にアシスタントが見つかりません", "Nie znaleziono asystentów na tym komputerze ({device})", "На этом {device} помощники не найдены", "未在此 {device} 上找到助手"]),
    text("anotherApp", "Another app", ["Eine andere App", "Otra app", "Une autre app", "Aplikasi lain", "Un’altra app", "ほかのアプリ", "Inna aplikacja", "Другое приложение", "其他应用"]),
    text("copyAddress", "Copy address", ["Adresse kopieren", "Copiar dirección", "Copier l’adresse", "Salin alamat", "Copia indirizzo", "アドレスをコピー", "Kopiuj adres", "Скопировать адрес", "复制地址"]),
    text("mayDo", "What they may do", ["Was sie dürfen", "Lo que pueden hacer", "Ce qu’ils peuvent faire", "Yang boleh mereka lakukan", "Cosa possono fare", "許可する操作", "Co mogą robić", "Что им разрешено", "允许它们做什么"]),
    text("allowedActions", "Allowed actions", ["Erlaubte Aktionen", "Acciones permitidas", "Actions autorisées", "Tindakan yang diizinkan", "Azioni consentite", "許可された操作", "Dozwolone działania", "Разрешённые действия", "允许的操作"]),
    text("onlySelected", "Only see the layers I select", ["Nur ausgewählte Ebenen sehen", "Ver solo las capas que selecciono", "Ne voir que les calques sélectionnés", "Hanya melihat layer yang saya pilih", "Vedere solo i livelli che seleziono", "選択したレイヤーだけを見せる", "Widzą tylko wybrane przeze mnie warstwy", "Видеть только выбранные мной слои", "只能看到我选择的图层"]),
    text("assistantsFolder", "Folder they can open and save in", ["Ordner zum Öffnen und Sichern", "Carpeta donde pueden abrir y guardar", "Dossier où ils peuvent ouvrir et enregistrer", "Folder tempat mereka membuka dan menyimpan", "Cartella in cui possono aprire e salvare", "開く・保存できるフォルダ", "Folder, w którym mogą otwierać i zapisywać", "Папка, где можно открывать и сохранять", "可打开和保存的文件夹"]),
    text("requireToken", "Require a secret token", ["Geheimes Token verlangen", "Exigir un token secreto", "Exiger un jeton secret", "Wajibkan token rahasia", "Richiedi un token segreto", "シークレットトークンを必須にする", "Wymagaj tajnego tokenu", "Требовать секретный токен", "要求提供密钥令牌"]),
    text("restartNotice", "Restart to use this change, then connect your assistants again.", ["Starte neu, damit die Änderung gilt, und verbinde deine Assistenten erneut.", "Reinicia para aplicar el cambio y vuelve a conectar tus asistentes.", "Redémarrez pour appliquer ce changement, puis reconnectez vos assistants.", "Mulai ulang agar perubahan ini berlaku, lalu sambungkan lagi asisten Anda.", "Riavvia per applicare la modifica, poi ricollega i tuoi assistenti.", "この変更を反映するには再起動し、アシスタントを接続し直してください。", "Uruchom ponownie, aby zastosować zmianę, a potem połącz asystentów jeszcze raz.", "Перезапустите, чтобы изменение вступило в силу, и подключите помощников снова.", "重新启动以应用此更改，然后重新连接您的助手。"]),
    text("cannotConnect", "AI assistants cannot connect", ["KI-Assistenten können sich nicht verbinden", "Los asistentes de IA no pueden conectarse", "Les assistants IA ne peuvent pas se connecter", "Asisten AI tidak bisa tersambung", "Gli assistenti IA non possono collegarsi", "AIアシスタントが接続できません", "Asystenci AI nie mogą się połączyć", "ИИ-помощники не могут подключиться", "AI 助手无法连接"]),
    text("portInUse", "Another app already uses port {port}. Quit it, then try again.", ["Eine andere App nutzt bereits Port {port}. Beende sie und versuche es erneut.", "Otra app ya usa el puerto {port}. Ciérrala e inténtalo de nuevo.", "Une autre app utilise déjà le port {port}. Quittez-la, puis réessayez.", "Aplikasi lain sudah memakai port {port}. Tutup aplikasi itu, lalu coba lagi.", "Un’altra app usa già la porta {port}. Chiudila, poi riprova.", "ほかのアプリがポート{port}を使用しています。終了してからもう一度お試しください。", "Inna aplikacja używa już portu {port}. Zamknij ją i spróbuj ponownie.", "Порт {port} уже занят другим приложением. Закройте его и повторите попытку.", "其他应用已在使用端口 {port}。请退出该应用后重试。"]),
    text("couldNotStart", "It could not start. Try again, or copy the details to report it.", ["Der Start ist fehlgeschlagen. Versuche es erneut oder kopiere die Details, um es zu melden.", "No se pudo iniciar. Inténtalo de nuevo o copia los detalles para informar del problema.", "Le démarrage a échoué. Réessayez, ou copiez les détails pour le signaler.", "Gagal dimulai. Coba lagi, atau salin detailnya untuk melapor.", "Avvio non riuscito. Riprova o copia i dettagli per segnalarlo.", "起動できませんでした。もう一度試すか、詳細をコピーして報告してください。", "Nie udało się uruchomić. Spróbuj ponownie albo skopiuj szczegóły, aby to zgłosić.", "Не удалось запустить. Повторите попытку или скопируйте подробности, чтобы сообщить о проблеме.", "无法启动。请重试，或复制详细信息进行报告。"]),
    text("allowAll", "Allow all", ["Alle erlauben", "Permitir todo", "Tout autoriser", "Izinkan semua", "Consenti tutto", "すべて許可", "Zezwól na wszystko", "Разрешить все", "全部允许"]),
    text("searchActions", "Search actions", ["Aktionen suchen", "Buscar acciones", "Rechercher des actions", "Cari tindakan", "Cerca azioni", "操作を検索", "Szukaj działań", "Поиск действий", "搜索操作"]),
    text("noAction", "No action called “{query}”", ["Keine Aktion namens „{query}“", "No hay ninguna acción llamada «{query}»", "Aucune action nommée « {query} »", "Tidak ada tindakan bernama “{query}”", "Nessuna azione chiamata “{query}”", "「{query}」という操作はありません", "Brak działania „{query}”", "Нет действия «{query}»", "没有名为“{query}”的操作"]),
    text("actionsRead", "Read the design", ["Design lesen", "Leer el diseño", "Lire le design", "Membaca desain", "Leggere il design", "デザインを読む", "Odczyt projektu", "Чтение дизайна", "读取设计"]),
    text("actionsChange", "Change layers", ["Ebenen ändern", "Cambiar capas", "Modifier les calques", "Mengubah layer", "Modificare i livelli", "レイヤーを変更", "Zmiana warstw", "Изменение слоёв", "更改图层"]),
    text("actionsComponents", "Components and variables", ["Komponenten und Variablen", "Componentes y variables", "Composants et variables", "Komponen dan variabel", "Componenti e variabili", "コンポーネントとバリアブル", "Komponenty i zmienne", "Компоненты и переменные", "组件和变量"]),
    text("actionsExport", "Export files", ["Dateien exportieren", "Exportar archivos", "Exporter des fichiers", "Mengekspor file", "Esportare file", "ファイルを書き出す", "Eksport plików", "Экспорт файлов", "导出文件"]),
    text("actionsFiles", "Open and create documents", ["Dokumente öffnen und anlegen", "Abrir y crear documentos", "Ouvrir et créer des documents", "Membuka dan membuat dokumen", "Aprire e creare documenti", "書類を開く・作成する", "Otwieranie i tworzenie dokumentów", "Открытие и создание документов", "打开和创建文档"]),
    text("actionsWeb", "Read web pages", ["Webseiten lesen", "Leer páginas web", "Lire des pages web", "Membaca halaman web", "Leggere pagine web", "Webページを読む", "Odczyt stron internetowych", "Чтение веб-страниц", "读取网页"]),
    text("actionsPaid", "Use paid image services", ["Bezahlte Bilddienste nutzen", "Usar servicios de imagen de pago", "Utiliser des services d’image payants", "Memakai layanan gambar berbayar", "Usare servizi di immagini a pagamento", "有料の画像サービスを使う", "Korzystanie z płatnych usług obrazów", "Платные сервисы изображений", "使用付费图片服务"]),
    // Problem log.
    text("recordProblems", "Record problems on this {device}", ["Probleme auf diesem {device} aufzeichnen", "Registrar los problemas en este {device}", "Enregistrer les problèmes sur ce {device}", "Catat masalah di {device} ini", "Registra i problemi su questo {device}", "この{device}に問題を記録", "Zapisuj problemy na tym komputerze ({device})", "Записывать проблемы на этом {device}", "在此 {device} 上记录问题"]),
    text("recordDetail", "Leaves this {device} only when you copy or save it", ["Verlässt diesen {device} nur, wenn du es kopierst oder sicherst", "Solo sale de este {device} si lo copias o lo guardas", "Ne quitte ce {device} que si vous le copiez ou l’enregistrez", "Keluar dari {device} ini hanya jika Anda menyalin atau menyimpannya", "Esce da questo {device} solo se lo copi o lo salvi", "コピーか保存をしたときだけこの{device}の外に出ます", "Opuszcza ten komputer ({device}) tylko, gdy skopiujesz lub zapiszesz", "Покидает этот {device}, только если вы скопируете или сохраните", "仅在您复制或保存时才会离开此 {device}"]),
    text("keepLast", "Keep the last", ["Die letzten behalten", "Conservar los últimos", "Garder les derniers", "Simpan yang terakhir", "Conserva gli ultimi", "保存する件数", "Zachowuj ostatnie", "Хранить последние", "保留最近"]),
    text("allParts", "All parts", ["Alle Bereiche", "Todas las partes", "Toutes les parties", "Semua bagian", "Tutte le parti", "すべての部分", "Wszystkie części", "Все части", "所有部分"]),
    text("noProblems", "No problems recorded", ["Keine Probleme aufgezeichnet", "No hay problemas registrados", "Aucun problème enregistré", "Tidak ada masalah tercatat", "Nessun problema registrato", "記録された問題はありません", "Brak zapisanych problemów", "Проблем не записано", "没有记录的问题"]),
    text("logCopied", "Problem log copied", ["Problemprotokoll kopiert", "Registro de problemas copiado", "Journal des problèmes copié", "Catatan masalah disalin", "Registro dei problemi copiato", "問題のログをコピーしました", "Skopiowano dziennik problemów", "Журнал проблем скопирован", "已复制问题日志"]),
    text("logSaved", "Problem log saved", ["Problemprotokoll gesichert", "Registro de problemas guardado", "Journal des problèmes enregistré", "Catatan masalah disimpan", "Registro dei problemi salvato", "問題のログを保存しました", "Zapisano dziennik problemów", "Журнал проблем сохранён", "已保存问题日志"]),
    text("logCleared", "Problem log cleared", ["Problemprotokoll gelöscht", "Registro de problemas borrado", "Journal des problèmes effacé", "Catatan masalah dibersihkan", "Registro dei problemi cancellato", "問題のログを消去しました", "Wyczyszczono dziennik problemów", "Журнал проблем очищен", "已清除问题日志"]),
    text("clearLogHeading", "Clear the problem log?", ["Problemprotokoll löschen?", "¿Borrar el registro de problemas?", "Effacer le journal des problèmes ?", "Hapus catatan masalah?", "Cancellare il registro dei problemi?", "問題の記録を消去しますか？", "Wyczyścić dziennik problemów?", "Очистить журнал проблем?", "清除问题日志？"]),
    // Settings: the Shortcuts page.
    text("searchShortcuts", "Search by name or press keys", ["Nach Namen suchen oder Tasten drücken", "Busca por nombre o pulsa las teclas", "Chercher par nom ou appuyer sur les touches", "Cari nama atau tekan tombolnya", "Cerca per nome o premi i tasti", "名前で検索、またはキーを押す", "Szukaj po nazwie lub naciśnij klawisze", "Найти по названию или нажать клавиши", "按名称搜索或按下快捷键"]),
    text("showShortcuts", "Which shortcuts to show", ["Welche Tastenkürzel anzeigen", "Qué atajos mostrar", "Raccourcis à afficher", "Pintasan yang ditampilkan", "Scorciatoie da mostrare", "表示するショートカット", "Które skróty pokazać", "Какие сочетания показать", "显示哪些快捷键"]),
    text("filterChanged", "Changed", ["Geändert", "Cambiados", "Modifiés", "Diubah", "Modificate", "変更済み", "Zmienione", "Изменённые", "已更改"]),
    text("filterWithoutKeys", "Without keys", ["Ohne Tasten", "Sin teclas", "Sans touches", "Tanpa tombol", "Senza tasti", "キーなし", "Bez klawiszy", "Без клавиш", "无按键"]),
    text("showAllShortcuts", "Show all shortcuts", ["Alle Tastenkürzel anzeigen", "Mostrar todos los atajos", "Afficher tous les raccourcis", "Tampilkan semua pintasan", "Mostra tutte le scorciatoie", "すべてのショートカットを表示", "Pokaż wszystkie skróty", "Показать все сочетания", "显示所有快捷键"]),
    text("pressKeys", "Press the new keys", ["Neue Tasten drücken", "Pulsa las teclas nuevas", "Appuyez sur les nouvelles touches", "Tekan tombol barunya", "Premi i nuovi tasti", "新しいキーを押す", "Naciśnij nowe klawisze", "Нажмите новые клавиши", "按下新的按键"]),
    text("escCancels", "Esc cancels", ["Esc bricht ab", "Esc cancela", "Échap annule", "Esc membatalkan", "Esc annulla", "Escでキャンセル", "Esc anuluje", "Esc отменяет", "Esc 取消"]),
    text("backspaceRemoves", "⌫ removes", ["⌫ entfernt", "⌫ quita", "⌫ supprime", "⌫ menghapus", "⌫ rimuove", "⌫で削除", "⌫ usuwa", "⌫ удаляет", "⌫ 移除"]),
    text("changedFrom", "Changed from {keys}", ["Geändert von {keys}", "Antes: {keys}", "Auparavant : {keys}", "Sebelumnya {keys}", "Prima: {keys}", "変更前: {keys}", "Poprzednio: {keys}", "Раньше: {keys}", "原为 {keys}"]),
    text("keysTaken", "{keys} already belongs to {command}", ["{keys} gehört schon zu {command}", "{keys} ya es de {command}", "{keys} est déjà attribué à {command}", "{keys} sudah dipakai {command}", "{keys} appartiene già a {command}", "{keys} はすでに {command} で使われています", "{keys} ma już {command}", "{keys} уже занято: {command}", "{keys} 已用于{command}"]),
    text("keepKeys", "Keep {keys}", ["{keys} behalten", "Conservar {keys}", "Garder {keys}", "Tetap {keys}", "Tieni {keys}", "{keys} のまま", "Zostaw {keys}", "Оставить {keys}", "保留 {keys}"]),
    text("useKeysHere", "Use {keys} here", ["{keys} hier verwenden", "Usar {keys} aquí", "Utiliser {keys} ici", "Pakai {keys} di sini", "Usa {keys} qui", "{keys} をここで使う", "Użyj {keys} tutaj", "Назначить {keys} сюда", "在此使用 {keys}"]),
    text("keyOfSystem", "The system needs {keys}. Press other keys.", ["Das System braucht {keys}. Drücke andere Tasten.", "El sistema necesita {keys}. Pulsa otras teclas.", "Le système a besoin de {keys}. Choisissez d’autres touches.", "Sistem memakai {keys}. Tekan tombol lain.", "{keys} serve al sistema. Premi altri tasti.", "{keys} はシステムが使います。別のキーを押してください。", "System potrzebuje {keys}. Naciśnij inne klawisze.", "{keys} нужно системе. Нажмите другие клавиши.", "系统需要 {keys}。请按其他按键。"]),
    text("keyOfTyping", "{keys} is needed to type and move around. Press other keys.", ["{keys} wird zum Tippen und Bewegen gebraucht. Drücke andere Tasten.", "{keys} hace falta para escribir y moverse. Pulsa otras teclas.", "{keys} sert à écrire et à se déplacer. Choisissez d’autres touches.", "{keys} dipakai untuk mengetik dan berpindah. Tekan tombol lain.", "{keys} serve per scrivere e spostarsi. Premi altri tasti.", "{keys} は入力と移動に使います。別のキーを押してください。", "{keys} służy do pisania i poruszania się. Naciśnij inne klawisze.", "{keys} нужно для ввода и перемещения. Нажмите другие клавиши.", "{keys} 用于输入和移动。请按其他按键。"]),
    text("keyUnknown", "This key cannot be a shortcut. Press other keys.", ["Diese Taste geht nicht als Tastenkürzel. Drücke andere Tasten.", "Esta tecla no sirve como atajo. Pulsa otras teclas.", "Cette touche ne peut pas être un raccourci. Choisissez d’autres touches.", "Tombol ini tidak bisa jadi pintasan. Tekan tombol lain.", "Questo tasto non può essere una scorciatoia. Premi altri tasti.", "このキーはショートカットに使えません。別のキーを押してください。", "Ten klawisz nie może być skrótem. Naciśnij inne klawisze.", "Эту клавишу нельзя назначить. Нажмите другие клавиши.", "此按键不能作为快捷键。请按其他按键。"]),
    text("resetAll", "Reset all", ["Alle zurücksetzen", "Restablecer todo", "Tout réinitialiser", "Atur ulang semua", "Reimposta tutto", "すべてリセット", "Resetuj wszystko", "Сбросить все", "全部重置"]),
    text("resetShortcutsHeading", "Reset all shortcuts?", ["Alle Tastenkürzel zurücksetzen?", "¿Restablecer todos los atajos?", "Réinitialiser tous les raccourcis ?", "Atur ulang semua pintasan?", "Reimpostare tutte le scorciatoie?", "すべてのショートカットをリセットしますか？", "Zresetować wszystkie skróty?", "Сбросить все сочетания клавиш?", "重置所有快捷键？"]),
    text("resetShortcutsDetail", "Every command gets its first keys back. The keys you chose are lost.", ["Jeder Befehl bekommt seine ursprünglichen Tasten zurück. Deine eigenen Tasten gehen verloren.", "Cada comando recupera sus teclas originales. Las teclas que elegiste se pierden.", "Chaque commande retrouve ses touches d’origine. Les touches que vous avez choisies sont perdues.", "Setiap perintah kembali ke tombol awalnya. Tombol pilihanmu akan hilang.", "Ogni comando riprende i tasti originali. I tasti che hai scelto vanno persi.", "各コマンドは最初のキーに戻ります。自分で選んだキーは失われます。", "Każde polecenie odzyska pierwotne klawisze. Wybrane przez Ciebie klawisze przepadną.", "Все команды получат исходные клавиши. Выбранные вами клавиши будут потеряны.", "所有命令将恢复最初的按键。你选择的按键会丢失。"]),
    text("boardsOnly", "Boards only", ["Nur in Boards", "Solo en pizarras", "Tableaux uniquement", "Hanya di papan", "Solo nelle lavagne", "ボードのみ", "Tylko na tablicach", "Только на досках", "仅限白板"]),
    text("fixedKeys", "Always the same", ["Immer gleich", "Siempre iguales", "Toujours les mêmes", "Selalu sama", "Sempre gli stessi", "変更できないキー", "Zawsze takie same", "Всегда одинаковые", "固定按键"]),
    text("gestureHold", "hold", ["halten", "mantener", "maintenir", "tahan", "tieni premuto", "押し続ける", "przytrzymaj", "удерживать", "按住"]),
    text("gestureDrag", "drag", ["ziehen", "arrastrar", "glisser", "seret", "trascina", "ドラッグ", "przeciągnij", "перетащить", "拖动"]),
    text("gestureClick", "click", ["klicken", "clic", "cliquer", "klik", "clic", "クリック", "kliknij", "щёлкнуть", "点按"]),
    text("zoomWhileHeld", "Zoom while held", ["Zoomen, solange gedrückt", "Zoom mientras se mantiene", "Zoomer tant que maintenu", "Zoom selama ditahan", "Zoom finché premuto", "押している間ズーム", "Powiększanie podczas przytrzymania", "Масштаб, пока удерживается", "按住时缩放"]),
    text("measureDistances", "Measure distances", ["Abstände messen", "Medir distancias", "Mesurer les distances", "Ukur jarak", "Misura le distanze", "距離を測る", "Mierz odległości", "Измерить расстояния", "测量距离"]),
    text("duplicateByDragging", "Duplicate layers", ["Ebenen duplizieren", "Duplicar capas", "Dupliquer les calques", "Duplikat layer", "Duplica i livelli", "レイヤーを複製", "Powiel warstwy", "Дублировать слои", "复制图层"]),
    text("selectDeepest", "Select the innermost layer", ["Innerste Ebene auswählen", "Seleccionar la capa más interna", "Sélectionner le calque le plus profond", "Pilih layer terdalam", "Seleziona il livello più interno", "一番内側のレイヤーを選択", "Zaznacz najgłębszą warstwę", "Выбрать самый вложенный слой", "选择最内层图层"]),
    text("keepParent", "Move layers without changing their frame", ["Ebenen verschieben, ohne ihren Rahmen zu wechseln", "Mover capas sin cambiar de marco", "Déplacer des calques sans changer de cadre", "Pindahkan layer tanpa ganti frame", "Sposta i livelli senza cambiare frame", "フレームを変えずにレイヤーを移動", "Przesuń warstwy bez zmiany ramki", "Переместить слои, не меняя фрейм", "移动图层而不更改所属画框"]),
    text("pickStroke", "Pick a stroke colour with the eyedropper", ["Konturfarbe mit der Pipette aufnehmen", "Elegir color de trazo con el cuentagotas", "Prélever une couleur de contour avec la pipette", "Ambil warna garis dengan pipet", "Preleva il colore del tratto con il contagocce", "スポイトで線の色を取る", "Pobierz kolor obrysu kroplomierzem", "Взять цвет обводки пипеткой", "用吸管拾取描边颜色"]),
    text("editOrConfirm", "Edit the selected layer, or finish", ["Ausgewählte Ebene bearbeiten oder fertigstellen", "Editar la capa seleccionada o terminar", "Modifier le calque sélectionné ou terminer", "Edit layer yang dipilih, atau selesai", "Modifica il livello selezionato o termina", "選択したレイヤーを編集、または完了", "Edytuj zaznaczoną warstwę lub zakończ", "Изменить выбранный слой или завершить", "编辑所选图层或完成"]),
    // The canvas and its panels.
    text("showComments", "Show comments", ["Kommentare anzeigen", "Mostrar comentarios", "Afficher les commentaires", "Tampilkan komentar", "Mostra commenti", "コメントを表示", "Pokaż komentarze", "Показывать комментарии", "显示评论"]),
    text("designMemoryForLayer", "Design memory for this layer", ["Design-Gedächtnis für diese Ebene", "Memoria de diseño de esta capa", "Mémoire de design de ce calque", "Memori desain untuk layer ini", "Memoria di design di questo livello", "このレイヤーのデザインメモリー", "Pamięć projektu dla tej warstwy", "Память дизайна для этого слоя", "此图层的设计记忆"]),
    text("missingFont", "Missing font: {font}", ["Fehlende Schrift: {font}", "Fuente faltante: {font}", "Police manquante : {font}", "Font hilang: {font}", "Font mancante: {font}", "不足しているフォント: {font}", "Brakująca czcionka: {font}", "Отсутствует шрифт: {font}", "缺失字体：{font}"]),
    text("missingFonts", "Missing fonts: {fonts}", ["Fehlende Schriften: {fonts}", "Fuentes faltantes: {fonts}", "Polices manquantes : {fonts}", "Font hilang: {fonts}", "Font mancanti: {fonts}", "不足しているフォント: {fonts}", "Brakujące czcionki: {fonts}", "Отсутствуют шрифты: {fonts}", "缺失字体：{fonts}"]),
    text("resizeSidebar", "Resize sidebar", ["Breite der Seitenleiste ändern", "Cambiar el ancho de la barra lateral", "Redimensionner la barre latérale", "Ubah lebar sidebar", "Ridimensiona la barra laterale", "サイドバーの幅を変更", "Zmień szerokość paska bocznego", "Изменить ширину боковой панели", "调整侧边栏宽度"]),
    text("resizePages", "Resize pages and layers", ["Größe von Seiten und Ebenen ändern", "Cambiar el tamaño de páginas y capas", "Redimensionner les pages et les calques", "Ubah tinggi halaman dan layer", "Ridimensiona pagine e livelli", "ページとレイヤーの高さを変更", "Zmień wysokość stron i warstw", "Изменить высоту страниц и слоёв", "调整页面和图层的高度"]),
    text("autoLayoutValue", "Auto layout value", ["Auto-Layout-Wert", "Valor de auto-layout", "Valeur d’auto-layout", "Nilai auto layout", "Valore dell’auto-layout", "オートレイアウトの値", "Wartość auto-layoutu", "Значение автораскладки", "自动布局数值"]),
    text("foldLine", "Fold line", ["Zeile einklappen", "Contraer línea", "Réduire la ligne", "Ciutkan baris", "Comprimi riga", "行を折りたたむ", "Zwiń wiersz", "Свернуть строку", "折叠此行"]),
    text("unfoldLine", "Unfold line", ["Zeile ausklappen", "Expandir línea", "Développer la ligne", "Bentangkan baris", "Espandi riga", "行を展開", "Rozwiń wiersz", "Развернуть строку", "展开此行"]),
    text("foldedCode", "folded code", ["eingeklappter Code", "código contraído", "code réduit", "kode yang diciutkan", "codice compresso", "折りたたまれたコード", "zwinięty kod", "свёрнутый код", "已折叠的代码"]),
    text("menu", "Menu", ["Menü", "Menú", "Menu", "Menu", "Menu", "メニュー", "Menu", "Меню", "菜单"]),
    text("zoomOptions", "Zoom options", ["Zoomoptionen", "Opciones de zoom", "Options de zoom", "Opsi zoom", "Opzioni di zoom", "ズームのオプション", "Opcje powiększenia", "Параметры масштаба", "缩放选项"]),
    text("zoomPercentage", "Zoom percentage", ["Zoom in Prozent", "Porcentaje de zoom", "Pourcentage de zoom", "Persentase zoom", "Percentuale di zoom", "ズームのパーセント", "Powiększenie w procentach", "Масштаб в процентах", "缩放百分比"]),
    text("justify", "Justify", ["Blocksatz", "Justificar", "Justifier", "Rata kiri-kanan", "Giustifica", "両端揃え", "Wyjustuj", "По ширине", "两端对齐"]),
    text("trackSizing", "Track sizing", ["Spurgröße", "Tamaño de la pista", "Taille de la piste", "Ukuran baris atau kolom", "Dimensione della traccia", "行と列のサイズ", "Rozmiar ścieżki", "Размер дорожки", "行列尺寸"]),
    text("sizeLimit", "Size limit", ["Größenlimit", "Límite de tamaño", "Limite de taille", "Batas ukuran", "Limite di dimensione", "サイズの制限", "Limit rozmiaru", "Ограничение размера", "尺寸限制"]),
    text("topPadding", "Top padding", ["Innenabstand oben", "Relleno superior", "Marge intérieure haute", "Padding atas", "Padding superiore", "上パディング", "Dopełnienie górne", "Отступ сверху", "上内边距"]),
    text("rightPadding", "Right padding", ["Innenabstand rechts", "Relleno derecho", "Marge intérieure droite", "Padding kanan", "Padding destro", "右パディング", "Dopełnienie prawe", "Отступ справа", "右内边距"]),
    text("bottomPadding", "Bottom padding", ["Innenabstand unten", "Relleno inferior", "Marge intérieure basse", "Padding bawah", "Padding inferiore", "下パディング", "Dopełnienie dolne", "Отступ снизу", "下内边距"]),
    text("leftPadding", "Left padding", ["Innenabstand links", "Relleno izquierdo", "Marge intérieure gauche", "Padding kiri", "Padding sinistro", "左パディング", "Dopełnienie lewe", "Отступ слева", "左内边距"]),
    text("topStroke", "Top stroke weight", ["Linienstärke oben", "Grosor del trazado superior", "Épaisseur du contour en haut", "Ketebalan stroke atas", "Spessore tratto superiore", "上の線の太さ", "Grubość górnego obrysu", "Толщина обводки сверху", "上描边粗细"]),
    text("rightStroke", "Right stroke weight", ["Linienstärke rechts", "Grosor del trazado derecho", "Épaisseur du contour à droite", "Ketebalan stroke kanan", "Spessore tratto destro", "右の線の太さ", "Grubość prawego obrysu", "Толщина обводки справа", "右描边粗细"]),
    text("bottomStroke", "Bottom stroke weight", ["Linienstärke unten", "Grosor del trazado inferior", "Épaisseur du contour en bas", "Ketebalan stroke bawah", "Spessore tratto inferiore", "下の線の太さ", "Grubość dolnego obrysu", "Толщина обводки снизу", "下描边粗细"]),
    text("leftStroke", "Left stroke weight", ["Linienstärke links", "Grosor del trazado izquierdo", "Épaisseur du contour à gauche", "Ketebalan stroke kiri", "Spessore tratto sinistro", "左の線の太さ", "Grubość lewego obrysu", "Толщина обводки слева", "左描边粗细"]),
    text("effectType", "Effect type", ["Effekttyp", "Tipo de efecto", "Type d’effet", "Jenis efek", "Tipo di effetto", "エフェクトの種類", "Rodzaj efektu", "Тип эффекта", "效果类型"]),
    text("mixedGuidesHelp", "Click + to replace mixed guides", ["Klicke auf +, um gemischte Hilfslinien zu ersetzen", "Haz clic en + para reemplazar guías mixtas", "Cliquez sur + pour remplacer les repères mixtes", "Klik + untuk mengganti guide campuran", "Fai clic su + per sostituire le guide miste", "+ をクリックして混合ガイドを置換", "Kliknij +, aby zastąpić mieszane prowadnice", "Нажмите +, чтобы заменить смешанные направляющие", "点击 + 替换混合参考线"]),
    // Colors: the picker, and what a swatch or a field is called before its variable.
    text("colorPicker", "Color picker", ["Farbauswahl", "Selector de color", "Sélecteur de couleur", "Pemilih warna", "Selettore colore", "カラーピッカー", "Wybór koloru", "Выбор цвета", "取色器"]),
    text("documentColor", "Document color {number}", ["Dokumentfarbe {number}", "Color del documento {number}", "Couleur du document {number}", "Warna dokumen {number}", "Colore del documento {number}", "ドキュメントの色 {number}", "Kolor dokumentu {number}", "Цвет документа {number}", "文档颜色 {number}"]),
    text("colorModel", "Color model", ["Farbmodell", "Modelo de color", "Modèle de couleur", "Model warna", "Modello di colore", "カラーモデル", "Model kolorów", "Цветовая модель", "颜色模型"]),
    text("gradientType", "Gradient type", ["Farbverlaufstyp", "Tipo de degradado", "Type de dégradé", "Jenis gradient", "Tipo di sfumatura", "グラデーションの種類", "Rodzaj gradientu", "Тип градиента", "渐变类型"]),
    text("gradientStops", "Gradient stops", ["Farbverlaufspunkte", "Paradas del degradado", "Arrêts du dégradé", "Gradient stop", "Punti della sfumatura", "グラデーションの分岐点", "Punkty gradientu", "Точки градиента", "渐变色标"]),
    text("gradientStop", "Gradient stop {number}", ["Farbverlaufspunkt {number}", "Parada de degradado {number}", "Arrêt de dégradé {number}", "Gradient stop {number}", "Punto di sfumatura {number}", "グラデーションの分岐点 {number}", "Punkt gradientu {number}", "Точка градиента {number}", "渐变色标 {number}"]),
    text("stopColor", "Stop color", ["Farbe des Stopps", "Color de la parada", "Couleur de l’arrêt", "Warna stop", "Colore del punto", "分岐点の色", "Kolor punktu", "Цвет точки", "色标颜色"]),
    text("angular", "Angular", ["Winkel", "Angular", "Angulaire", "Angular", "Angolare", "円錐", "Kątowy", "Угловой", "角度"]),
    text("solidFill", "solid fill", ["einfarbige Füllung", "relleno sólido", "remplissage uni", "fill solid", "riempimento pieno", "単色の塗り", "jednolite wypełnienie", "сплошная заливка", "纯色填充"]),
    text("gradientFill", "gradient fill", ["Farbverlaufsfüllung", "relleno degradado", "remplissage dégradé", "fill gradient", "riempimento sfumato", "グラデーションの塗り", "wypełnienie gradientem", "градиентная заливка", "渐变填充"]),
    text("meshFill", "mesh fill", ["Netzfüllung", "relleno de malla", "remplissage maille", "fill mesh", "riempimento a maglia", "メッシュの塗り", "wypełnienie siatką", "заливка сеткой", "网格填充"]),
    text("imageFill", "image fill", ["Bildfüllung", "relleno de imagen", "remplissage image", "fill gambar", "riempimento immagine", "画像の塗り", "wypełnienie obrazem", "заливка изображением", "图片填充"]),
    text("solidStroke", "solid stroke", ["einfarbige Kontur", "trazo sólido", "contour uni", "stroke solid", "contorno pieno", "単色の線", "jednolity obrys", "сплошная обводка", "纯色描边"]),
    text("shadowColor", "shadow color", ["Schattenfarbe", "color de la sombra", "couleur de l’ombre", "warna bayangan", "colore dell’ombra", "影の色", "kolor cienia", "цвет тени", "阴影颜色"]),
    text("fieldNumber", "number", ["Zahl", "número", "nombre", "angka", "numero", "数値", "liczba", "число", "数字"]),
    text("fieldBoolean", "boolean", ["Wahrheitswert", "booleano", "booléen", "boolean", "booleano", "ブール値", "wartość logiczna", "логическое значение", "布尔值"]),
    text("fieldText", "string", ["Text", "texto", "texte", "teks", "testo", "テキスト", "tekst", "текст", "文本"]),
    text("pickFromCanvas", "Click the canvas to pick a color (Esc cancels)", ["Klicke auf die Arbeitsfläche, um eine Farbe aufzunehmen (Esc bricht ab)", "Haz clic en el lienzo para tomar un color (Esc cancela)", "Cliquez sur le canevas pour prélever une couleur (Échap annule)", "Klik canvas untuk mengambil warna (Esc membatalkan)", "Fai clic sulla tela per prelevare un colore (Esc annulla)", "キャンバスをクリックして色を取得（Escでキャンセル）", "Kliknij kanwę, aby pobrać kolor (Esc anuluje)", "Щёлкните холст, чтобы взять цвет (Esc отменяет)", "点击画布拾取颜色（Esc 取消）"]),
    // Notices, file dialogs and the About window.
    text("imageUnreadable", "Could not read that image file.", ["Diese Bilddatei konnte nicht gelesen werden.", "No se pudo leer ese archivo de imagen.", "Impossible de lire ce fichier image.", "Berkas gambar itu tidak bisa dibaca.", "Impossibile leggere quel file immagine.", "この画像ファイルを読み込めませんでした。", "Nie udało się odczytać tego pliku obrazu.", "Не удалось прочитать этот файл изображения.", "无法读取该图片文件。"]),
    text("placedNoImage", "Could not place {name}: it holds no image.", ["{name} konnte nicht platziert werden: Die Datei enthält kein Bild.", "No se pudo colocar {name}: no contiene ninguna imagen.", "Impossible de placer {name} : aucune image à l’intérieur.", "Tidak bisa menempatkan {name}: tidak ada gambar di dalamnya.", "Impossibile inserire {name}: non contiene immagini.", "{name} を配置できませんでした: 画像が含まれていません。", "Nie udało się umieścić {name}: brak obrazu w pliku.", "Не удалось поместить {name}: в файле нет изображения.", "无法置入 {name}：其中没有图片。"]),
    text("exported", "Exported {name}", ["{name} exportiert", "Se exportó {name}", "{name} exporté", "{name} diekspor", "{name} esportato", "{name} をエクスポートしました", "Wyeksportowano {name}", "Экспортировано: {name}", "已导出 {name}"]),
    counted("exportedFiles", "Exported {count} files", [&[("one", "{count} Datei exportiert"), ("many", "{count} Dateien exportiert")], &[("one", "Se exportó {count} archivo"), ("many", "Se exportaron {count} archivos")], &[("one", "{count} fichier exporté"), ("many", "{count} fichiers exportés")], &[("one", "{count} berkas diekspor"), ("many", "{count} berkas diekspor")], &[("one", "{count} file esportato"), ("many", "{count} file esportati")], &[("one", "{count} 個のファイルをエクスポートしました"), ("many", "{count} 個のファイルをエクスポートしました")], &[("one", "Wyeksportowane pliki: {count}"), ("many", "Wyeksportowane pliki: {count}")], &[("one", "Экспортировано файлов: {count}"), ("many", "Экспортировано файлов: {count}")], &[("one", "已导出 {count} 个文件"), ("many", "已导出 {count} 个文件")]]),
    counted("variantCount", "{count} variants", [&[("one", "{count} Variante"), ("many", "{count} Varianten")], &[("one", "{count} variante"), ("many", "{count} variantes")], &[("one", "{count} variante"), ("many", "{count} variantes")], &[("one", "{count} variant"), ("many", "{count} variant")], &[("one", "{count} variante"), ("many", "{count} varianti")], &[("one", "{count} 個のバリアント"), ("many", "{count} 個のバリアント")], &[("one", "Warianty: {count}"), ("many", "Warianty: {count}")], &[("one", "Вариантов: {count}"), ("many", "Вариантов: {count}")], &[("one", "{count} 个变体"), ("many", "{count} 个变体")]]),
    text("designFiles", "Design files", ["Designdateien", "Archivos de diseño", "Fichiers de design", "Berkas desain", "File di design", "デザインファイル", "Pliki projektów", "Файлы дизайна", "设计文件"]),
    text("figmaDesign", "Figma design", ["Figma-Design", "Diseño de Figma", "Design Figma", "Desain Figma", "Design Figma", "Figma デザイン", "Projekt Figma", "Дизайн Figma", "Figma 设计"]),
    text("pencilFile", "Pencil.dev file", ["Pencil.dev-Datei", "Archivo de Pencil.dev", "Fichier Pencil.dev", "Berkas Pencil.dev", "File Pencil.dev", "Pencil.dev ファイル", "Plik Pencil.dev", "Файл Pencil.dev", "Pencil.dev 文件"]),
    text("designTokens", "Design tokens", ["Design-Tokens", "Design tokens", "Design tokens", "Design tokens", "Design token", "デザイントークン", "Tokeny projektowe", "Дизайн-токены", "设计令牌"]),
    text("aboutPairdraw", "About Pairdraw", ["Über Pairdraw", "Acerca de Pairdraw", "À propos de Pairdraw", "Tentang Pairdraw", "Informazioni su Pairdraw", "Pairdrawについて", "O programie Pairdraw", "О программе Pairdraw", "关于 Pairdraw"]),
    text("keychainLocked", "The system credential store is locked", ["Der Schlüsselspeicher des Systems ist gesperrt", "El almacén de credenciales del sistema está bloqueado", "Le gestionnaire d’identifiants du système est verrouillé", "Penyimpanan kredensial sistem terkunci", "L’archivio credenziali del sistema è bloccato", "システムの認証情報ストアがロックされています", "Systemowy magazyn poświadczeń jest zablokowany", "Системное хранилище учётных данных заблокировано", "系统凭据存储已锁定"]),
    text("keychainUnavailable", "The system credential store is unavailable", ["Der Schlüsselspeicher des Systems ist nicht verfügbar", "El almacén de credenciales del sistema no está disponible", "Le gestionnaire d’identifiants du système n’est pas disponible", "Penyimpanan kredensial sistem tidak tersedia", "L’archivio credenziali del sistema non è disponibile", "システムの認証情報ストアを利用できません", "Systemowy magazyn poświadczeń jest niedostępny", "Системное хранилище учётных данных недоступно", "系统凭据存储不可用"]),
    text("keyNotSaved", "The key could not be saved.", ["Der Schlüssel konnte nicht gespeichert werden.", "No se pudo guardar la clave.", "Impossible d’enregistrer la clé.", "Kunci tidak bisa disimpan.", "Impossibile salvare la chiave.", "キーを保存できませんでした。", "Nie udało się zapisać klucza.", "Не удалось сохранить ключ.", "无法保存密钥。"]),
    // The macOS application and Window menus.
    text("menuWindow", "Window", ["Fenster", "Ventana", "Fenêtre", "Jendela", "Finestra", "ウインドウ", "Okno", "Окно", "窗口"]),
    text("menuMinimize", "Minimize", ["Im Dock ablegen", "Minimizar", "Réduire", "Minimalkan", "Contrai", "しまう", "Minimalizuj", "Свернуть", "最小化"]),
    text("menuZoom", "Zoom", ["Zoomen", "Zoom", "Agrandir", "Perbesar", "Ridimensiona", "拡大／縮小", "Zmień rozmiar", "Изменить масштаб", "缩放"]),
    text("quitPairdraw", "Quit Pairdraw", ["Pairdraw beenden", "Salir de Pairdraw", "Quitter Pairdraw", "Keluar dari Pairdraw", "Esci da Pairdraw", "Pairdrawを終了", "Zakończ Pairdraw", "Завершить Pairdraw", "退出 Pairdraw"]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn slots(text: &str) -> Vec<&str> {
        let mut slots: Vec<&str> = text
            .split('{')
            .skip(1)
            .filter_map(|rest| rest.split_once('}').map(|(name, _)| name))
            .collect();
        slots.sort_unstable();
        slots
    }

    #[test]
    fn every_language_the_app_offers_has_every_text() {
        let mut keys = HashSet::new();
        for message in NATIVE_MESSAGES {
            assert!(keys.insert(message.key), "{} is listed twice", message.key);
            assert!(!message.english.is_empty(), "{}", message.key);
            for locale in TRANSLATED_LOCALES {
                let texts: Vec<&str> = match message.translation(locale) {
                    Some(Translation::Text(text)) => vec![text],
                    Some(Translation::Plural(forms)) => {
                        let names: Vec<&str> = forms.iter().map(|(form, _)| *form).collect();
                        assert_eq!(names, ["one", "many"], "{} in {locale}", message.key);
                        forms.iter().map(|(_, text)| *text).collect()
                    }
                    None => panic!("{} has no {locale}", message.key),
                };
                for text in texts {
                    assert!(!text.trim().is_empty(), "{} has no {locale}", message.key);
                    let of_english = slots(message.english);
                    assert_eq!(slots(text), of_english, "{} in {locale}", message.key);
                }
            }
        }
    }

    #[test]
    fn a_text_is_found_by_its_key_and_language() {
        let found = crate::messages::translation("id", NAMESPACE, "pageCanvas");
        assert!(matches!(found, Some(Translation::Text("Kanvas"))));
        assert!(crate::messages::translation("id", NAMESPACE, "no-such-key").is_none());
        assert!(crate::messages::translation("en", NAMESPACE, "pageCanvas").is_none());
    }
}
