---
title: Zmienne
description: Zmienne projektu, kolekcje, tryby i powiązania z wypełnieniami w Pairdraw.
---

# Zmienne

Zmienne przechowują tokeny projektu przeznaczone do ponownego użycia: kolory, odstępy i inne właściwości, które można powiązać z obiektami. Po zmianie wartości zmiennej wszystkie obiekty, które jej używają, zostają zaktualizowane.

## Otwieranie okna zmiennych

Otwórz je z **Widok → Zmienne…**, z karty **Zmienne** w lewym panelu, wyszukując „Zmienne” skrótem <kbd>⌘</kbd><kbd>K</kbd> (<kbd>Ctrl</kbd> + <kbd>K</kbd>) albo, gdy żadna warstwa nie jest zaznaczona, z sekcji **Zmienne** w panelu właściwości. Menu **⋯** (**Więcej o zmiennych**) zawiera **Rozwiń**, które daje oknu większą część okna aplikacji.

Okno wymienia zmienne aktywnej kolekcji. Włącz **Szczegóły** w menu **⋯**, aby po prawej edytować zaznaczoną zmienną lub kolekcję, a poniżej widzieć arkusz stylów, który z nich powstaje. W wąskim oknie pokazuje jeden tryb naraz.

## Kolekcje

Zmienne są łączone w kolekcje. W szerokim oknie są wypisane na pasku bocznym wraz z liczbą zmiennych w każdej; w węższym znikają z paska bocznego.

- **Przejście do kolekcji:** kliknij ją na pasku bocznym lub jej kartę
- **Tworzenie kolekcji:** kliknij **+** obok **Kolekcje**
- **Zmiana nazwy lub usuwanie:** gdy żadna zmienna nie jest zaznaczona, prawa strona edytuje kolekcję: zmień jej nazwę albo usuń ją z menu **⋯** obok nazwy
- **Atrybut przełączania:** atrybut, który włącza tryby przełączane ręcznie, domyślnie `data-theme` dla kolekcji o nazwie Theme; wpisz inną nazwę, np. `data-color-scheme`, aby dopasować go do istniejącego kodu

## Tryby

Każda kolekcja może zawierać kilka trybów (na przykład Light i Dark). Tryby są wyświetlane na liście jako kolumny wartości, a zmienna ma wartość dla każdego trybu. Zarządza się nimi w ustawieniach kolekcji:

- **Dodawanie trybu:** kliknij **+** obok pozycji **Tryby**
- **Zmiana nazwy:** edytuj nazwę trybu
- **Duplikowanie, ustawianie jako domyślnego, usuwanie:** użyj menu **⋯** obok trybu (**Duplikuj tryb**, **Ustaw jako domyślny**, **Usuń tryb**)

Tryb domyślny jest **Zawsze włączony** i trafia do `:root`. Każdy inny tryb ma pole **Obowiązuje, gdy**, które określa, kiedy tryb przejmuje kontrolę w wyeksportowanym arkuszu stylów; wygenerowany CSS jest pokazany poniżej:

| Obowiązuje, gdy | CSS |
| --- | --- |
| **przełączono ręcznie** | atrybut przełączania kolekcji z trybem jako wartością, na przykład `[data-theme="dark"]` dla trybu Dark kolekcji Theme |
| **system jest w trybie ciemnym** / **system jest w trybie jasnym** | `@media (prefers-color-scheme: dark)` / `light` |
| **włączony jest wysoki kontrast** | `@media (prefers-contrast: more)` |
| **włączone jest ograniczenie ruchu** | `@media (prefers-reduced-motion: reduce)` |
| **ekran jest węższy niż** / **ekran jest szerszy niż** szerokość | `@media (max-width: 640px)` / `min-width` |
| **kontener jest węższy niż** / **kontener jest szerszy niż** szerokość | `@container (max-width: 640px)` / `min-width` |
| **Własny CSS** | dowolny selektor albo zapytanie `@media`, `@supports` lub `@container` |

Na obszarze roboczym warstwa pokazuje tryb, gdy ustawisz ją na ten tryb, niezależnie od warunku. W wyeksportowanym kodzie tryb przełączany ręcznie włącza się przez dodanie jego atrybutu do elementu, więc warstwy ustawione na ten tryb są eksportowane z tym atrybutem. Warstwy ustawione na tryb z dowolnym innym warunkiem, także z własnymi selektorami, są eksportowane z wartościami dosłownymi zamiast tokenów, ponieważ o tym, kiedy tryb obowiązuje, decyduje arkusz stylów, a nie warstwa.

## Praca ze zmiennymi

### Wartości z formułą

Pole wartości zmiennej liczbowej przyjmuje liczbę, inną zmienną albo formułę. Zacznij wpisywać nazwę zmiennej i wybierz ją z listy albo wybierz **Użyj zmiennej**: zmienna pojawia się jako etykieta, a pole pokazuje wynik formuły, np. `= 16px`. Etykiety są zapisywane według identyfikatora, więc zmiana nazwy zmiennej nie psuje formuły. Zmienne logiczne, tekstowe i kolorów zachowują swój przełącznik, pole tekstowe lub wybór koloru; wybierz obok **Użyj formuły**, aby zamiast tego wpisać formułę.

- Liczby używają `+`, `-`, `*`, `/` i nawiasów: `space/base * 4`.
- Wartości logiczne używają `and`, `or` i `not` oraz porównują liczby operatorami `==`, `!=`, `<`, `<=`, `>` i `>=`: `viewport > 1024 and not loading`. `==` i `!=` porównują też tekst.
- Tekst zapisuje się w cudzysłowie podwójnym, a `+` łączy go z innym tekstem, liczbą lub wartością logiczną: `"Hello, " + name`. `text(count)` zapisuje liczbę tak jak Figma, z dwoma miejscami po przecinku, chyba że jest całkowita: `3`, `1.50`.
- `if(warunek, wtedy, w_przeciwnym_razie)` wybiera jedną z dwóch liczb, tekstów, wartości logicznych lub kolorów: `if(compact, 8, 16)`, `if(dark, gray/900, #FFFFFF)`. Kolory zapisuje się jako `#RRGGBB` albo `#RRGGBBAA` z przezroczystością.
- `truthy(value)` daje fałsz dla `0`, pustego tekstu oraz słów `false`, `no` i `off`, a prawdę dla wszystkiego innego, tak jak odczytuje je Figma.
- Nieznane zmienne, odwołania cykliczne, mieszane typy i dzielenie przez zero są zgłaszane po opuszczeniu pola, a zapisana wartość pozostaje bez zmian.

Wynik podąża za trybami zmiennych każdej warstwy i aktualizuje powiązane warstwy, gdy zmieni się używana w nim zmienna. Formuły używają zapisanych jednostek, więc długości są w pikselach. Lista pokazuje wynik każdej formuły; najedź na ikonę formuły, aby ją odczytać.

W arkuszu stylów formuła liczbowa jest zapisywana jako `calc()` na używanych zmiennych, np. `calc(var(--spacing-md) * 2 - var(--spacing-base))`, i deklarowana ponownie w każdym trybie, który zmienia którąś z nich. Formuły z `if()`, tekstem lub wartościami logicznymi nie mają postaci CSS i są pomijane w arkuszu stylów. **Wyrażenie CSS** zastępuje wartość tylko w CSS. Pliki tokenów projektowych zawierają wynik każdej formuły, a samą formułę w `$extensions`. Formuły przetrwają kopiowanie i wklejanie, udostępnianie, cofanie i zapis `.fig`, a wyrażenia koloru i przezroczystości z Figmy zachowują odwołania do zmiennych.

Zmienne są grupowane według folderów w ich nazwach (`Brand/Primary` jest widoczna jako *Primary* w folderze *Brand*) i pokazują nazwę CSS oraz jedną wartość dla każdego trybu.

- **Tworzenie zmiennej:** kliknij **Utwórz zmienną** (lub **+**) i wybierz typ; nowa zmienna otworzy się do edycji
- **Zaznaczanie:** kliknij wiersz albo poruszaj się strzałkami i naciśnij Enter. Kliknięcie z Shift zaznacza zakres, a kliknięcie z Cmd (Ctrl w Windows i Linuksie) dodaje wiersz lub usuwa go z zaznaczenia
- **Filtrowanie:** wpisz tekst w pasku wyszukiwania, aby filtrować według nazwy, nazwy CSS, opisu lub wartości, np. `--color-brand`, koloru szesnastkowego albo zmiennej, na którą wskazuje alias, z tolerancją literówek jak w palecie poleceń; kliknij grupę na pasku bocznym, aby pokazać tylko ją i grupy w niej zawarte, albo użyj **Filtruj według typu** w menu **⋯**, aby pokazać tylko niektóre typy
- **Zmiana nazwy lub edycja w miejscu:** kliknij dwukrotnie nazwę albo wartość liczbową lub tekstową na liście
- **Prawy przycisk myszy:** zmień nazwę, zduplikuj (**Duplikuj**), przenieś do grupy lub nowej grupy (**Przenieś do grupy**, **Nowa grupa…**) albo usuń (**Usuń zmienne**) zaznaczone zmienne; usuwa je też Delete lub Backspace
- **Zmiana kolejności:** przeciągnij wiersz; kolejność jest zapisywana w pliku
- **Zaznaczonych kilka:** prawa strona przenosi je do grupy, duplikuje albo usuwa
- **Cofnij i ponów:** Cmd+Z oraz Cmd+Shift+Z lub Cmd+Y (Ctrl w systemach Windows i Linux) działają w oknie tak jak na obszarze roboczym, jeden krok na zmianę. Enter zatwierdza pole i wraca do listy; dopóki pole zawiera niezatwierdzony tekst, Cmd+Z cofa wpisywanie

Zaznaczenie zmiennej pozwala edytować:

- **Nazwa** i **Nazwa CSS:** pozostaw nazwę CSS pustą, aby utworzyć ją z nazwy i zakresów, na przykład `--color-brand-primary`. Wpisz nazwę bez `--`; nazwa, której CSS nie może użyć, jest oznaczana i nie jest zapisywana
- **Jednostka:** dla liczb `px`, `rem`, `%`, `ms`, `s`, `deg` albo brak; wartości wpisuje się w tej jednostce
- **Wartość** lub **Wartości:** po jednej dla każdego trybu; kolor otwiera wybór koloru. Przycisk zmiennej (**Użyj zmiennej**) obok wartości kieruje ją do innej zmiennej tego samego typu, czyli aliasu, który podąża za tą zmienną; **Odłącz zmienną** przywraca wartość, którą pokazywał
- **Wyrażenie CSS:** dla liczb wybierz **Dodaj wyrażenie CSS** w menu **⋯** wartości, aby zamiast wartości zapisać CSS, np. `clamp(1rem, 4vw, var(--spacing-md))`, podczas gdy obszar roboczy nadal rysuje wartość. Nazwy tokenów uzupełniają się jako `var(--name)` i są pokazywane jako etykiety, przycisk zmiennej wstawia jedną z nich, a niezamknięta funkcja, nieznany token lub wartość, której jednostka tokenu nie przyjmuje, są zgłaszane po opuszczeniu pola. Wyrażenie pozostaje, gdy wartość zmienia się między liczbą, zmienną i formułą; usuniesz je z tego samego menu
- **Zakresy:** dla jakich właściwości zmienna jest proponowana
- **Opis**
- **Ukryj przy publikowaniu:** pliki, które używają tego jako biblioteki, nie widzą zmiennej

## Arkusz stylów

Gdy włączone są **Szczegóły**, dół okna pokazuje aktywną kolekcję jako właściwości niestandardowe CSS. **Eksportuj** kopiuje zmienne całego dokumentu jako CSS albo motyw Tailwind v4, dzięki czemu aliasy do innych kolekcji są rozwiązywane.

## Import i eksport tokenów projektowych

Zmienne i style przechodzą między Pairdraw, Figmą i kodem jako [tokeny projektowe W3C](https://www.designtokens.org/):

- **Eksport:** w menu **Eksportuj** wybierz **Eksportuj jako tokeny projektowe**. Archiwum zip zawiera po jednym pliku na każdy tryb kolekcji, który Figma importuje jako tryb; style tekstu i efektów jako tokeny typografii i cieni; oraz resolver, który łączy je dla narzędzi takich jak Style Dictionary
- **Import:** kliknij **Importuj** i wybierz pliki tokenów lub zip. Działają pliki z Figmy, resolver z plikami, które wskazuje, oraz motywy Tokens Studio
- **Wybór miejsca:** zanim cokolwiek się zmieni, okno pokazuje każdą znalezioną kolekcję i tryb oraz to, dokąd trafią: do nowej kolekcji lub trybu, do istniejącego albo nigdzie. Zmienne i style o tej samej nazwie są aktualizowane, a reszta dodawana; nic nie jest usuwane. Okno podaje, co zostanie dodane, zaktualizowane i pominięte, oraz dlaczego pominięto każdy token
- Import to jeden krok: **Cofnij** wycofuje go w całości

## Synchronizacja z arkuszem stylów

Właściwości niestandardowe z pliku CSS stają się zmiennymi, a zmienne wracają do pliku. Wybierz **Synchronizuj z CSS**, przycisk lub pozycję menu **⋯**:

- **Importuj zmienne CSS…** wczytuje plik `.css`. `:root`, `html` i `@theme` z Tailwinda zawierają domyślne wartości każdej kolekcji; `[data-theme="dark"]`, klasa taka jak `.dark` oraz bloki `:root` w `@media`, `@supports` lub `@container` stają się trybami z tym warunkiem. Kolory, długości w `px` lub `rem`, czasy trwania, liczby, tekst w cudzysłowie i listy fontów stają się zmiennymi, `var(--name)` aliasem, a `calc()` lub `clamp()` zachowuje swój CSS jako wyrażenie CSS. To samo okno importu pokazuje, dokąd trafi każda kolekcja i tryb, zanim cokolwiek się zmieni
- **Pobierz z** ponownie wczytuje połączony plik i pokazuje, co się zmieniło. Arkusz wyeksportowany z dokumentu wraca na te same zmienne i tryby
- **Zapisz do** zapisuje zmienne bezpośrednio w połączonym pliku: zmienione wartości są przepisywane w ich własnym zapisie, brakujące dopisywane do ich bloku, a komentarze, inne reguły i właściwości bez zmiennej zostają bez zmian. Nic nie jest usuwane.
- **Pobieraj, gdy plik się zmieni** importuje każdy zapis połączonego pliku, jako jeden krok cofania

## Wklejanie między dokumentami

Warstwy skopiowane w jednym otwartym dokumencie i wklejone do innego mogą przenieść zmienne i style, których używają. Przed wklejeniem okno pyta, jak to zrobić:

- **Tak, zaimportuj** — dodaje zmienne i style, dzięki czemu wklejone warstwy pozostają z nimi połączone
- **Wklej bez zmian** — wkleja warstwy z wartościami, które pokazywały, bez połączenia ze zmiennymi czy stylami
- **Użyj istniejących** lub **Dodaj pod nową nazwą** — gdy ten dokument ma już kolekcję lub styl o tej samej nazwie, wybierz w każdym wierszu: użyj tej z dokumentu, w której zmienne są dopasowywane po nazwie, a brakujące zostają dodane, albo dodaj kopię pod nową nazwą, na przykład „Spacing 2”

Wklejenie to jeden krok: **Cofnij** usuwa warstwy i wszystko, co zostało dodane. **Wklej właściwości** w ten sam sposób używa kolekcji i stylów o tej samej nazwie.

## Powiązywanie zmiennych z wypełnieniami

W sekcji „Wypełnienie” panelu właściwości użyj **Zastosuj zmienną**, aby powiązać zmienną koloru z wypełnieniem warstwy.

- **Powiązanie:** wybierz zmienną koloru z listy. Wypełnienie pokazuje nazwę zmiennej.
- **Odłączenie:** otwórz listę ponownie i wybierz **Odłącz zmienną**, aby usunąć powiązanie. Wypełnienie zachowuje obliczoną wartość koloru.

Gdy wartość zmiennej się zmienia (albo po przełączeniu trybu), wszystkie powiązane wypełnienia aktualizują się automatycznie.

## Wskazówki

- Łącz powiązane tokeny w kolekcje, na przykład `Primitives` dla kolorów źródłowych, `Semantic` dla aliasów znaczeniowych i `Spacing` dla odstępów.
- Tryby są przydatne do przełączania motywu: wartości Light i Dark można zdefiniować w tej samej kolekcji.
- Zmienne obsługują aliasy: kolekcja `Semantic` może odwoływać się do wartości z kolekcji `Primitives`.
- Wypełnienia i wybór koloru opisano na stronie [Kształty](./drawing-shapes).
