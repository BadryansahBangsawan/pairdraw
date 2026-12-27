---
title: Kształty
description: Tworzenie prostokątów, elips, linii, ramek, sekcji, wielokątów i gwiazd w Pairdraw.
play: shapes
---

# Kształty

Dok narzędzi na dole obszaru roboczego zawiera narzędzia do tworzenia kształtów, ramek i sekcji. Wybierz narzędzie, a następnie kliknij i przeciągnij wskaźnik po obszarze roboczym.

<PlayCanvas />

## Narzędzia

| Narzędzie | Klawisz | Wynik |
|-----------|---------|-------|
| Prostokąt | <kbd>R</kbd> | Rysuje prostokąt |
| Elipsa | <kbd>O</kbd> | Rysuje elipsę |
| Linia | <kbd>L</kbd> | Rysuje linię |
| Ramka | <kbd>F</kbd> lub <kbd>A</kbd> | Rysuje ramkę (kontener na inne obiekty) |
| Sekcja | <kbd>Shift</kbd> + <kbd>S</kbd> | Rysuje sekcję (przejmuje sąsiednie obiekty, które w całości obejmuje) |

## Umieszczanie obrazów

Wybierz **Plik → Umieść obraz…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>K</kbd> lub <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>K</kbd> w systemach Windows i Linux) albo kliknij przycisk obrazu w doku, a następnie wskaż pliki PNG, JPEG, WebP, GIF, AVIF lub SVG. Zostaną umieszczone obok siebie jako jeden krok, który można cofnąć. Pliki obrazów można też upuścić na obszar roboczy.

Narzędzie **Karteczka** jest w doku obok narzędzia Tekst. W pliku projektowym nie ma klawisza.

## Dodatkowe kształty

Menu narzędzia Prostokąt w doku zawiera dodatkowe kształty:

- **Wielokąt:** domyślnie wielokąt o trzech bokach (trójkąt);
- **Gwiazda:** pięć ramion i promień wewnętrzny 0,38.

Wielokąt i Gwiazda nie mają skrótów klawiaturowych — wybiera się je z tego menu.

## Dostosowywanie paska narzędzi

Kliknij pasek narzędzi prawym przyciskiem i wybierz **Dostosuj pasek narzędzi…** albo otwórz **Ustawienia → Obszar roboczy → Pasek narzędzi**, aby go zmienić:

- Wyłącz przełącznik narzędzia, aby je ukryć. Ukryte narzędzia zachowują skróty klawiaturowe. Narzędzie **Przesuń** jest zawsze widoczne.
- Przeciągnij narzędzie, aby zmienić jego kolejność. Upuszczone wewnątrz pola dołącza do tego menu; upuszczone w odstępie między polami staje się osobnym przyciskiem; upuszczone na inne narzędzie tworzy z nim wspólne menu.
- Menu **⋯** narzędzia przesuwa je w górę lub w dół, grupuje albo wyjmuje z grupy.

**Resetuj** przywraca pierwotny układ.

## Rysowanie z ograniczeniami

Przytrzymaj <kbd>Shift</kbd> podczas przeciągania, aby ograniczyć kształt:

- prostokąt → kwadrat (równa szerokość i wysokość);
- elipsa → koło;
- linia → przyciąganie co 45°.

## Właściwości kształtu

Po narysowaniu kształtu zaznacz go, aby edytować jego właściwości w panelu właściwości.

### Wypełnienie

Każdy kształt może mieć wypełnienie. Sekcja Wypełnienie obsługuje:

- **Kolor jednolity** — wybierz kolor w próbniku HSV albo wpisz wartość szesnastkową. Próbnik wymienia kolory dokumentu.
- **Gradient** — liniowy, radialny, kątowy lub diamentowy, z edytowalnymi punktami gradientu. Gdy próbnik gradientu jest otwarty, obszar roboczy pokazuje jego uchwyty: przeciągnij koniec lub punkt promienia, aby go przesunąć, przytrzymaj <kbd>Shift</kbd>, aby obracać co 15°, i przeciągnij kwadrat punktu gradientu, aby przesunąć go wzdłuż linii.
- **Siatka** — siatka kolorowych punktów, które przenikają się na warstwie. Karta Siatka pokazuje każdy punkt: zaznacz go, aby zmienić jego kolor, albo zmień **Kolumny** i **Wiersze**, (do 4 w każdym kierunku).
- **Obraz** — wybierz plik obrazu jako wypełnienie albo wklej adres w polu **Adres URL obrazu** i wybierz **Wczytaj**, aby pobrać z sieci obraz o rozmiarze do 64 MB.

Wypełnienie obrazem ma jeden z pięciu trybów: **Wypełnij** pokrywa warstwę i przycina obraz, **Dopasuj** pokazuje cały obraz wewnątrz warstwy, **Rozciągnij** rozciąga cały obraz do proporcji warstwy, **Przytnij** pozwala wybrać widoczną część obrazu, a **Kafelki** powtarza obraz.

Aby przyciąć lub przekadrować obraz na obszarze roboczym, kliknij dwukrotnie warstwę, naciśnij <kbd>Enter</kbd>, gdy jest zaznaczona, albo wybierz **Przytnij obraz** z menu kontekstowego lub z wypełnienia obrazem. Obraz pojawia się w całości, przygaszony poza warstwą. Przeciągnij uchwyty warstwy, aby przyciąć, przeciągnij obraz, aby przesunąć go pod warstwą, i przeciągnij jego narożne punkty, aby go przeskalować. <kbd>Enter</kbd> lub <kbd>Esc</kbd> kończy.

### Obrys

Każdy kształt może mieć obrys. Jego właściwości:

- **Grubość** — wspólna albo osobna dla każdego boku (góra, prawa, dół, lewa), ustawiana przez **Boki obrysu**.
- **Kolor** — kolor jednolity z przezroczystością.
- **Wyrównanie** — wewnątrz, pośrodku lub na zewnątrz krawędzi kształtu.
- **Zakończenia** — Brak, okrągłe, kwadratowe, strzałka liniowa, strzałka trójkątna.
- **Łączenia** — ostre, ścięte, okrągłe.
- **Kreskowanie** — długość kreski i przerwy.

### Promień narożników

Dostępny dla prostokątów, ramek, komponentów, instancji, wielokątów i gwiazd. Kliknij przełącznik niezależnych narożników, aby ustawić każdy narożnik (lewy górny, prawy górny, lewy dolny, prawy dolny) osobno; narożniki wielokąta lub gwiazdy mają wspólny promień, który zaokrągla też narożniki wewnętrzne.

Na obszarze roboczym najedź na zaznaczony prostokąt, aby pokazać uchwyt w każdym narożniku, i przeciągnij jeden z nich, aby zaokrąglić narożniki. Równe narożniki zmieniają się razem, a różne pojedynczo; przytrzymaj <kbd>⌥</kbd>, aby odwrócić to zachowanie, i <kbd>⇧</kbd>, aby zaokrąglać do dziesiątek. Wielokąt lub gwiazda ma jeden uchwyt promienia, pod górnym wierzchołkiem, który zaokrągla wszystkie narożniki; przeciągnij uchwyt na następnym wierzchołku wokół środka, aby zmienić liczbę wierzchołków, a uchwyt gwiazdy na pierwszym wierzchołku wewnętrznym do środka lub od środka, aby zmienić jej proporcję. Uchwyty są ukryte, gdy kształt ma na ekranie mniej niż 108 pikseli szerokości; powiększ widok, aby do nich dotrzeć.

### Łuki elipsy

Zaznacz elipsę, aby zobaczyć jej łuk w panelu właściwości: **Początek** to kąt, od którego zaczyna się łuk, w stopniach; **Zakres** to część pełnego obrotu, którą obejmuje, w procentach; a **Proporcja** to rozmiar otworu pośrodku jako procent elipsy, do pierścieni i wykresów pierścieniowych. Wpisz wartość lub użyj uchwytów elipsy na obszarze roboczym.

### Efekty

Efekty wizualne dodaje się w sekcji Efekty:

- **Cień** — przesunięcie, promień rozmycia, rozciągnięcie i kolor;
- **Cień wewnętrzny** — te same ustawienia, renderowany wewnątrz kształtu;
- **Rozmycie warstwy** — rozmywa cały obiekt;
- **Rozmycie tła** — rozmywa zawartość za obiektem;
- **Rozmycie pierwszego planu** — rozmywa zawartość przed obiektem.

Kliknij **+**, aby dodać efekt. Ikona oka włącza i wyłącza efekt.

## Ramki i sekcje

**Ramki** są kontenerami. Przeciągnij kształty do ramki, aby stały się jej elementami, albo zacznij rysować wewnątrz niej: nowy kształt trafia do ramki pod punktem, w którym zaczynasz. Narysowanie ramki nad istniejącymi obiektami umieszcza w niej niezablokowane obiekty, które w całości obejmuje. Nowe ramki przycinają zawartość (wyłącz **Przytnij zawartość**, aby elementy były widoczne poza ramką), a ramki obsługują [automatyczny układ](./auto-layout).

Po wybraniu narzędzia Ramka panel właściwości pokazuje zwijane grupy gotowych rozmiarów dla telefonów, tabletów, komputerów, prezentacji, zegarków, papieru, mediów społecznościowych, zasobów Figma Community i archiwalnych urządzeń. Wybranie rozmiaru tworzy ramkę o tym rozmiarze i wraca do narzędzia Przesuń.

**Sekcje** to kontenery, które przejmują sąsiednie obiekty w całości objęte podczas rysowania, przesuwania lub zmiany rozmiaru. Przydają się do dzielenia dużych obszarów roboczych na logiczne części.

## Skróty klawiaturowe

| Działanie | macOS | Windows / Linux |
|-----------|-------|-----------------|
| Prostokąt | <kbd>R</kbd> | <kbd>R</kbd> |
| Elipsa | <kbd>O</kbd> | <kbd>O</kbd> |
| Linia | <kbd>L</kbd> | <kbd>L</kbd> |
| Ramka | <kbd>F</kbd> lub <kbd>A</kbd> | <kbd>F</kbd> lub <kbd>A</kbd> |
| Sekcja | <kbd>⇧</kbd><kbd>S</kbd> | <kbd>Shift</kbd> + <kbd>S</kbd> |
| Kwadrat lub koło | <kbd>Shift</kbd> + przeciąganie | <kbd>Shift</kbd> + przeciąganie |

## Wskazówki

- Sekcje mogą leżeć na stronie lub w innej sekcji, nie wewnątrz ramek.
- Ramki z [automatycznym układem](./auto-layout) pozwalają budować układy responsywne.
- [Eksportuj](./exporting) pojedyncze kształty lub grupy jako obrazy z panelu właściwości.
