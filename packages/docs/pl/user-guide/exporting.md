---
title: Eksport i pliki
description: Eksport obrazów, SVG i wybranych obiektów do .fig oraz otwieranie dokumentów .fig i .pen w Pairdraw.
---

# Eksport i pliki

Pairdraw eksportuje pojedyncze obiekty jako obrazy albo osobne dokumenty `.fig` i otwiera pełne dokumenty `.fig` i `.pen`.

## Eksport obrazów

Zaznacz obiekt i użyj sekcji Eksport w panelu właściwości.

Przycisk **Eksport** w prawym górnym rogu otwiera kartę, która zapisuje po jednym pliku dla każdej zaznaczonej warstwy albo dla każdej ramki strony, gdy nic nie jest zaznaczone. Wybierz PNG, JPG, WEBP, SVG, PDF, HTML lub JSX oraz skalę od 1× do 4× (na początku 2×) dla PNG, JPG i WEBP. PNG może mieć przezroczyste tło albo kolor strony. Przy kilku plikach wybierasz folder, a plik, którego eksport się nie powiódł, można ponowić.

### Ustawienia eksportu

- **Skala:** 0,5×, 0,75×, 1×, 1,5×, 2×, 3× lub 4× (tylko PNG, JPG i WEBP).
- **Format:** PNG (przezroczyste tło), JPG (białe tło), WEBP (przezroczyste tło), SVG (wektor), PDF albo HTML.

**Plik → Eksportuj zaznaczenie…** eksportuje zaznaczenie jako PNG, SVG lub `.fig`, a <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd> od razu eksportuje je jako PNG.

Można dodać kilka ustawień eksportu, aby jednym ruchem wyeksportować ten sam obiekt w różnych skalach lub formatach. Przycisk z okiem pokazuje podgląd na tle szachownicy.

### Sposoby eksportu

| Sposób | macOS | Windows / Linux |
|--------|-------|-----------------|
| Skrót klawiaturowy (PNG) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>E</kbd> |
| Menu Plik | **Plik → Eksportuj zaznaczenie** (PNG, SVG lub `.fig`) | **Plik → Eksportuj zaznaczenie** (PNG, SVG lub `.fig`) |
| Panel właściwości | Kliknij przycisk **Eksport** w sekcji | Kliknij przycisk **Eksport** w sekcji |
| Prawy górny róg | **Eksport** | **Eksport** |

O miejsce zapisu pliku pyta systemowe okno dialogowe.

## HTML, PDF i jakość

- **Wiersze JPG i WEBP** mają pole jakości od 1 do 100 (domyślnie 90), zapisywane razem z warstwą.
- **PDF** przy kilku zaznaczonych warstwach tworzy jeden plik PDF ze stroną na każdą warstwę, w kolejności zaznaczenia, każdą w rozmiarze swojej warstwy.
- **Plik › Eksportuj ramki do PDF…** zapisuje ramki strony jako jeden plik PDF, ze stroną na każdą ramkę w kolejności warstw, każdą w rozmiarze swojej ramki. Liczą się też ramki w sekcjach, a luźne kształty, teksty i grupy nie. Przy zaznaczonych warstwach eksportowane są tylko one.
- **HTML** zapisuje warstwę jako stronę internetową. Przycisk opcji obok formatu decyduje, czy dołączyć szkielet HTML (cała strona albo fragment do wklejenia), czy stylować przez CSS czy Tailwind, czy osadzić obrazy, czy zapisać je jako osobne pliki (w folderze `.assets` obok pliku), oraz czy zapisywać jako atrybuty nazwy warstw (`data-name`, domyślnie włączone) i identyfikatory warstw (`data-pairdraw-node-id`, domyślnie wyłączone).
- Eksport HTML przenosi tryb mieszania warstwy jako `mix-blend-mode`, tak jak już robił to eksport SVG. „Rozjaśnianie liniowe” staje się `plus-lighter`; „Ściemnianie liniowe” eksportuje się płasko, ponieważ Chrome, Edge i Firefox nie implementują `plus-darker`. „Normalny” i „Przepuszczanie” nie dodają trybu mieszania.
- W panelu Kod komponenty Vue i React mogą brać ikony z Lucide, Heroicons lub Font Awesome zamiast z Iconify, a komponenty React także z React Icons; ikona, której pakiet nie ma, zostaje przy Iconify.

## Kopiuj/Wklej jako

Oprócz eksportu do pliku możesz skopiować zaznaczenie do schowka w kilku formatach przez menu kontekstowe (prawy przycisk → Kopiuj/Wklej jako):

| Działanie | macOS | Windows / Linux |
|-----------|-------|-----------------|
| Kopiuj jako tekst | — | — |
| Kopiuj jako SVG | — | — |
| Kopiuj jako PNG | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Kopiuj jako JSX | — | — |
| Kopiuj jako HTML | — | — |

- **Kopiuj jako tekst** — kopiuje widoczną treść tekstową zaznaczenia.
- **Kopiuj jako SVG** — kopiuje zaznaczenie jako znaczniki SVG (do wklejenia w edytorach kodu, Inkscape itp.).
- **Kopiuj jako PNG** — renderuje w skali 2× i kopiuje do schowka (gotowe do wklejenia w Slacku, Notion itp.).
- **Kopiuj jako JSX** — kopiuje reprezentację Pairdraw JSX (zgodną z `renderJSX()`).
- **Kopiuj jako HTML** — kopiuje zaznaczenie jako znaczniki HTML.

## Dokumenty .fig i .pen

Pairdraw używa formatu `.fig` dla pełnych dokumentów — tego samego formatu binarnego co Figma — i otwiera również dokumenty `.pen`.

### Otwieranie

| Działanie | macOS | Windows / Linux |
|-----------|-------|-----------------|
| Otwórz plik | <kbd>⌘</kbd><kbd>O</kbd> | <kbd>Ctrl</kbd> + <kbd>O</kbd> |

Otwiera się okno wyboru pliku z filtrem na pliki `.fig`, `.jam` i `.pen`.

Możesz też przeciągnąć na okno plik `.fig`, `.pen` lub inny obsługiwany dokument; otworzy się w nowej karcie. Obrazy i pliki SVG upuszczone na obszar roboczy są zamiast tego umieszczane w dokumencie.

Dokument `.pen`, który importuje biblioteki `.pen`, otwiera się z używanymi komponentami bibliotek, wczytanymi z plików wskazanych względem dokumentu, a zapis zapisuje te importy z powrotem, więc ponownie otwarty plik łączy te same biblioteki. W dokumencie są to komponenty biblioteki tylko do odczytu; zmieniaj je w bibliotece. Komponenty, których biblioteki nie można odczytać, są przerywanymi symbolami zastępczymi. Aplikacja czyta biblioteki z folderu dokumentu i folderów pod nim. CLI czyta biblioteki w katalogu roboczym. Węzły skryptu i przeglądarki, których Pairdraw nie uruchamia, również otwierają się jako symbole zastępcze z zachowanym plikiem skryptu lub adresem strony.

### Zapisywanie

| Działanie | macOS | Windows / Linux |
|-----------|-------|-----------------|
| Zapisz | <kbd>⌘</kbd><kbd>S</kbd> | <kbd>Ctrl</kbd> + <kbd>S</kbd> |
| Zapisz jako | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>S</kbd> |

- **Zapisz** nadpisuje bieżący plik bez okna dialogowego.
- **Zapisz jako** otwiera okno zapisu, w którym wybierasz nowe miejsce, jako `.fig` lub `.pen`.

Zapisane pliki są skompresowane i zawierają miniaturę widoczną w menedżerach plików.

Gdy nic nie jest zaznaczone, sekcja **Dokument** w panelu właściwości określa stopień kompresji dokumentu. **Szybka** odpowiada zapisowi samej Figmy. **Mniejszy plik** i **Najmniejszy plik** zmniejszają plik, ale wydłużają zapis, co najbardziej widać w dużych dokumentach, a najmniej w plikach złożonych głównie z obrazów. Wybór jest zapisywany w pliku, a Figma otwiera wszystkie trzy warianty.

### Zgodność w obie strony

Pliki zapisane przez Pairdraw można otworzyć w Figmie i odwrotnie. Niektóre złożone dokumenty tracą wierność wizualną; zobacz [Format pliku](/reference/file-format).

## Skróty klawiaturowe

| Działanie | macOS | Windows / Linux |
|-----------|-------|-----------------|
| Eksportuj zaznaczenie jako PNG | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>E</kbd> |
| Kopiuj jako PNG | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Otwórz plik | <kbd>⌘</kbd><kbd>O</kbd> | <kbd>Ctrl</kbd> + <kbd>O</kbd> |
| Zapisz | <kbd>⌘</kbd><kbd>S</kbd> | <kbd>Ctrl</kbd> + <kbd>S</kbd> |
| Zapisz jako | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>S</kbd> |

## Wskazówki

- Dla ekranów o dużej gęstości pikseli eksportuj w skali 2× lub 3×.
- JPG zawsze ma białe tło — jeśli potrzebujesz przezroczystości, użyj PNG lub WEBP.
- Eksport SVG przydaje się, gdy potrzebujesz formatu wektorowego do dalszej edycji w Illustratorze, Inkscape lub kodzie.
- Miniatura w wyeksportowanych plikach `.fig` umożliwia podgląd w menedżerach plików i w oknie wyboru plików Figmy.
