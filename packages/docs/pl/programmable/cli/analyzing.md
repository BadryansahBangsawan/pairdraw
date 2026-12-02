---
title: Analiza projektu
description: Sprawdzanie kolorów, typografii, odstępów i powtarzających się struktur w plikach .fig.
---

# Analiza projektu

Polecenia `analyze` sprawdzają cały system projektowy z terminala: znajdują niespójności, wyodrębniają rzeczywistą paletę i wykrywają struktury, które czekają na przekształcenie w komponenty.

## Kolory

```sh
pairdraw analyze colors design.fig
```

Polecenie znajduje wszystkie kolory w pliku, liczy ich użycia i pokazuje histogram:

```
#1d1b20  ██████████████████████████████ 17155×
#49454f  ██████████████████████████████ 9814×
#ffffff  ██████████████████████████████ 8620×
#6750a4  ██████████████████████████████ 3967×
```

## Typografia

```sh
pairdraw analyze typography design.fig
```

Wynik zawiera wszystkie kombinacje rodziny, rozmiaru i grubości czcionki wraz z liczbą użyć. Pozwala to znaleźć jednorazowe style tekstu, które warto ujednolicić.

## Odstępy

```sh
pairdraw analyze spacing design.fig
```

Polecenie sprawdza wartości odstępów i dopełnienia w ramkach z automatycznym układem. Pomaga wykryć niespójności skali odstępów — na przykład przypadkowy odstęp `13px` pośród wartości `8/16/24`.

## Powtarzające się struktury

```sh
pairdraw analyze clusters design.fig
```

Polecenie znajduje powtarzające się układy obiektów, które można przekształcić w komponenty:

```
3771× frame "container" (100% match)
     size: 40×40, structure: Frame > [Frame]

2982× instance "Checkboxes" (100% match)
     size: 48×48, structure: Instance > [Frame]
```

## Pamięć projektu

Pamięć projektu dokumentu wymienia kolory, czcionki, rozmiary czcionek, odstępy i promienie narożników, których agenci mogą tam używać, informację, czy edycja z inną wartością jest cofana, czy tylko ostrzegana, zapisane decyzje oraz przypięte jako przykłady ramki. Ustawia się ją w panelu projektu, gdy nic nie jest zaznaczone:

```sh
pairdraw design-memory design.fig
pairdraw design-memory design.fig --json
```

`pairdraw lint` zgłasza warstwy, których wartości ją naruszają. Ponieważ CLI uruchamia człowiek, `pairdraw tool call` i `pairdraw eval` nigdy nie cofają edycji z powodu pamięci: wartości spoza niej wracają jako ostrzeżenia `design_memory` (dla `eval` na stderr), a polecenie kończy się kodem 0. Dodaj `--enforce-design-memory`, aby wywołanie zakończyło się błędem i niczego nie zapisało, gdy używa koloru lub czcionki odrzucanej przez pamięć, jak w kontroli CI. Uruchomienia `pairdraw agent` odrzucają takie edycje, tak jak agenci w aplikacji.

## Wyjście JSON

Wszystkie polecenia `analyze` obsługują `--json`, które zwraca wynik do przetwarzania maszynowego:

```sh
pairdraw analyze colors design.fig --json
```

Przekaż wynik do `jq`, użyj go w testach CI albo w skryptach pilnujących budżetu tokenów projektu.
