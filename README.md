# Hardcore Game of Life

Repozytorium zawiera dwie implementacje gry w życie Conwaya napisane w języku Rust:

- `simple/` – nieskomplikowana wersja terminalowa renderująca planszę w ASCII i wykonująca obliczenia na typach skalarowych.
- `hardcore/` – wysoko zoptymalizowana wersja wykorzystująca bitboardy, sieci zliczające CSA, SIMD (AVX2) i wielowątkowość z Rayonem.

## Wymagania

- Zainstalowany Rust w wersji stabilnej (instalacja: [https://rustup.rs](https://rustup.rs)), z toolchainem wspierającym edycję 2021.
- `hardcore/` domyślnie korzysta z instrukcji AVX2 na architekturze x86_64. Jeśli procesor ich nie obsługuje, kod automatycznie przełączy się na ścieżkę skalarową, ale wydajność będzie niższa.
- Środowisko terminalowe z obsługą znaków ANSI (dla wersji `simple` oraz flagi `--ascii` w `hardcore`), np. standardowy terminal w Linux/macOS/Windows Terminal.

## Struktura repozytorium

```
.
├── simple/      # Lekka wersja pokazowa z renderem ANSI/ASCII
└── hardcore/    # Zoptymalizowana implementacja z SIMD i Rayonem
```

Każdy katalog to osobny projekt Cargo; polecenia budowania i uruchamiania wykonujemy wewnątrz wybranego katalogu.

## Uruchamianie

### Wersja `simple/`

```
cd simple
cargo run --release
```

Domyślne parametry (zdefiniowane w `simple/src/main.rs`) to plansza 60×25, gęstość początkowa 0.20 i opóźnienie 80 ms między generacjami. Program korzysta ze świadomości torusowej (wrap na krawędziach) i można go zakończyć skrótem `Ctrl+C`.

### Wersja `hardcore/`

```
cd hardcore
cargo run --release -- --width 2048 --height 1024 --steps 200 --density 0.45 --threads 8
```

Najważniejsze parametry CLI (z wartościami domyślnymi):

- `-w`, `--width` (`1024`) – szerokość planszy w komórkach; **musi** być wielokrotnością 64.
- `-h`, `--height` (`1024`) – wysokość planszy.
- `-s`, `--steps` (`100`) – liczba generacji do wykonania.
- `-d`, `--density` (`0.5`) – prawdopodobieństwo żywej komórki przy inicjalizacji (0.0–1.0).
- `--seed` (`42`) – ziarno generatora losowego (umożliwia powtarzalne eksperymenty).
- `-t`, `--threads` (`0`) – liczba wątków Rayona; `0` oznacza domyślną konfigurację.
- `--ascii` – włącza drukowanie planszy w ASCII (zalecane tylko dla niewielkich plansz, np. ≤ 80×200, ponieważ spowalnia symulację).

Po wykonaniu symulacji program wypisuje rozmiar planszy, liczbę kroków, czas oraz osiągniętą przepustowość (generacje na sekundę) wraz z populacją końcową.

## Praca rozwojowa

- Aby analizować wydajność, uruchamiaj `hardcore/` w trybie release i eksperymentuj z różną liczbą wątków (`--threads`) oraz gęstością (`--density`).
- Dla testów wizualnych lub prezentacji użyj `simple/`, które dzięki prostocie kodu jest dobre do szybkich modyfikacji zasad gry.
- Obie aplikacje korzystają z wrapowania krawędzi (toroidalny wszechświat). Jeśli planujesz zmienić topologię lub reguły, zacznij od funkcji `step` w `simple/src/main.rs` oraz `step_row_scalar` / `step_row_avx2` w `hardcore/src`.