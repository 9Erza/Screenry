<div align="center">

# Screenry

**Profile monitorów, które przełączają się bezpiecznie.**

Zapisz ustawienie swoich ekranów, a potem zmieniaj cały układ jednym kliknięciem albo skrótem.

[English](README.md) · [**Polski**](README.pl.md)

[![CI](https://github.com/9Erza/Screenry/actions/workflows/ci.yml/badge.svg)](https://github.com/9Erza/Screenry/actions/workflows/ci.yml)
![Windows](https://img.shields.io/badge/Windows-11-0078D4?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-stable-B7410E?style=flat-square)
[![Licencja](https://img.shields.io/badge/licencja-GPL--3.0-2EA44F?style=flat-square)](NOTICE.pl.md)
![Status](https://img.shields.io/badge/status-w%20budowie-EAB45D?style=flat-square)

[Planowane funkcje](#planowane-funkcje) · [Plan (EN)](docs/PLAN.md) · [Bezpieczeństwo](SECURITY.pl.md) · [Wesprzyj projekt](https://buymeacoffee.com/9erza)

</div>

> [!NOTE]
> **Screenry jest na początku budowy.** Nie ma jeszcze nic do pobrania.

---

## Czym jest Screenry?

Jeden układ do pracy, drugi do gier, trzeci do filmów na telewizorze. W Windowsie za każdym razem trzeba
przeklikać ustawienia. Screenry ma zapisywać każdy układ jako profil z nazwą: które ekrany są włączone, ich
rozdzielczość, odświeżanie, obrót, położenie i to, który jest główny.

Ma to być mały, natywny program w zasobniku, który działa offline i nigdy nie zostawia Cię z czarnym ekranem.

## Planowane funkcje

- **Bezpieczne przełączanie:** układ jest sprawdzany przed zmianą, nowy trzeba potwierdzić, a bez odpowiedzi wraca
  poprzedni.
- **Pewne rozpoznawanie monitorów:** profil opisuje konkretny monitor, a nie „ekran 2”. Gdy Screenry nie umie
  odróżnić dwóch ekranów, zapyta.
- **Zasobnik i skróty globalne** do szybkiej zmiany oraz skrót awaryjny, który włącza wszystkie ekrany.
- **Reguły:** profil dla gry, stacji dokującej lub podłączonego monitora i powrót po wszystkim.
- **Wiersz poleceń** dla Stream Decka i skryptów.
- **Polski i angielski** od pierwszej wersji.
- **Prywatność:** bez konta i telemetrii, bez sieci, chyba że klikniesz sprawdzanie aktualizacji.

Najpierw powstaje wersja na Windows 11. macOS i Linux są planowane po wersji 1.0, z funkcjami, na które pozwalają
te systemy. Projekt i etapy opisuje [docs/PLAN.md](docs/PLAN.md) (po angielsku).

## Powiązane projekty

- **[Affix](https://github.com/9Erza/Affix):** lekki jak piórko menedżer affinity CPU dla Windows.
- **[FrameHub](https://github.com/9Erza/FrameHub):** sterowanie wydajnością w grach z profilami dla każdej gry.

## Autor i wsparcie

Autor: **[Eryk / 9Erza](https://github.com/9Erza)** · **[erza.studio](https://erza.studio)**

- Kod źródłowy: <https://github.com/9Erza/Screenry>
- Wsparcie rozwoju (dobrowolne): <https://buymeacoffee.com/9erza>

## Licencja

Screenry to wolne i otwarte oprogramowanie na licencji **[GNU GPL v3](LICENSE)** z wymogiem podania autora
([NOTICE.pl.md](NOTICE.pl.md)). W skrócie: możesz go używać, badać, zmieniać i udostępniać, ale każda udostępniona
wersja musi zostać otwarta na tej samej licencji, być oznaczona jako zmieniona i zachować podpis
*"Based on Screenry by Erza — https://github.com/9Erza/Screenry — https://erza.studio"* w oknie O programie i w README.

© 2026 Erza
