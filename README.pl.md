<div align="center">

# Screenry

**Profile monitorów, które przełączają się bezpiecznie.**

Zapisz ustawienie swoich ekranów, a potem zmieniaj cały układ jednym kliknięciem albo skrótem.

[English](README.md) · [**Polski**](README.pl.md)

[![CI](https://github.com/9Erza/Screenry/actions/workflows/ci.yml/badge.svg)](https://github.com/9Erza/Screenry/actions/workflows/ci.yml)
![Windows](https://img.shields.io/badge/Windows-11-0078D4?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-stable-B7410E?style=flat-square)
[![Licencja](https://img.shields.io/badge/licencja-GPL--3.0-2EA44F?style=flat-square)](NOTICE.pl.md)
[![Wydanie](https://img.shields.io/github/v/release/9Erza/Screenry?style=flat-square&color=EAB45D&label=wydanie)](https://github.com/9Erza/Screenry/releases/latest)

[Strona](https://erza.studio/screenry/) · [**Pobierz**](https://github.com/9Erza/Screenry/releases/latest) · [Zrzuty](#zrzuty-ekranu) · [Jak używać](#jak-używać) · [Plany](#plany) · [Plan (EN)](docs/PLAN.md) · [Bezpieczeństwo](SECURITY.pl.md) · [Wesprzyj projekt](https://buymeacoffee.com/9erza)

</div>

*Based on Screenry by Erza — https://github.com/9Erza/Screenry — https://erza.studio*

> [!NOTE]
> **To pierwsza wersja.** Do tej pory działała na jednym komputerze z trzema monitorami DisplayPort. Jeśli u Ciebie
> działa albo nie, [daj znać](https://github.com/9Erza/Screenry/issues).

## Zrzuty ekranu

<table>
  <tr>
    <td width="33%" valign="top"><img src="docs/images/screens-pl.png" alt="Układanie ekranów"></td>
    <td width="33%" valign="top"><img src="docs/images/shortcuts-pl.png" alt="Własne skróty"></td>
    <td width="33%" valign="top"><img src="docs/images/profiles-pl.png" alt="Profile"></td>
  </tr>
</table>

<p align="center"><img src="docs/images/about-pl.png" alt="O programie Screenry" width="50%"></p>

---

## Czym jest Screenry?

Jeden układ do pracy, drugi do gier, trzeci do filmów na telewizorze. W Windowsie za każdym razem trzeba
przeklikać ustawienia. Screenry zapisuje każdy układ jako profil z nazwą: które ekrany są włączone, ich
rozdzielczość, odświeżanie, obrót, położenie i to, który jest główny.

To mały, natywny program w zasobniku systemowym. Działa offline i jest zbudowany tak, żeby nigdy nie zostawić Cię
z czarnym ekranem.

## Co już działa

- **Profile:** zapisz obecny układ pod nazwą, przełącz się na niego, zaktualizuj go albo usuń.
- **Bezpieczne przełączanie:** Windows sprawdza układ przed zmianą, a Screenry odczytuje wynik po niej. Nowy lub zmieniony
  profil pokazuje na każdym ekranie 15-sekundowe odliczanie, a bez odpowiedzi wraca poprzedni układ. Jeśli Screenry
  zostanie przerwany w połowie, przy następnym uruchomieniu przywróci poprzedni układ.
- **Pewne rozpoznawanie monitorów:** profil opisuje konkretny monitor, a nie „ekran 2”. Gdy Screenry nie umie
  odróżnić dwóch ekranów, niczego nie zmienia i mówi dlaczego.
- **Jedno małe okno** (lewy przycisk na ikonie): układanie ekranów przeciąganiem, wybór głównego, włączanie
  i wyłączanie, rozdzielczość i odświeżanie. „Zastosuj” prosi o to samo 15-sekundowe potwierdzenie.
- **Profile w oknie:** przełączanie, zmiana nazwy, aktualizacja, eksport, import i usuwanie.
- **Wyłącz wszystkie monitory**, czyli usypianie; budzi je mysz albo klawisz. Skrót do tego jest wyłączony, dopóki go
  nie zaznaczysz w zakładce „Skróty”.
- **Własne skróty** dla profili oraz włączania i wyłączania ekranów; dwie funkcje nigdy nie mają tego samego.
- **Magnes:** przytrzymaj `Shift` przy przeciąganiu ekranu, aby wyrównać krawędzie, rogi i środki.
- **Start razem z Windows**, włączany w oknie ustawień albo w menu w zasobniku.
- **Eksport i import** profili, jako kopia zapasowa albo na inny komputer.
- **Menu w zasobniku i skróty globalne**, „Cofnij ostatnie przełączenie” i skrót awaryjny, który włącza wszystkie ekrany.
- **Polecenia** dla skryptów i Stream Decka.
- **Polski i angielski**, jeden delikatny jasny motyw (przy wysokim kontraście kolory z Windows).
- **Prywatność:** bez konta, bez telemetrii, bez sieci.

## Jak używać

Potrzebujesz Windows 11. Prawa administratora nie są potrzebne. Do wyboru są dwa pliki:

- `screenry-…-windows-x64-setup.exe`: instalator. Instaluje dla Twojego konta i dodaje pozycję w menu Start.
- `screenry-…-windows-x64-portable.exe`: sam program, jeden plik. Połóż go tam, gdzie może zostać, i uruchom.

Pobierzesz je z [najnowszego wydania](https://github.com/9Erza/Screenry/releases/latest); przy każdym leży suma kontrolna SHA-256. Pliki nie są podpisane, więc
Windows może pokazać „System Windows ochronił ten komputer”: wybierz „Więcej informacji”, a potem „Uruchom mimo to”.

Screenry siedzi obok zegara (ikona może być schowana pod strzałką). Lewy przycisk otwiera okno, prawy menu. Ustaw
ekrany w oknie albo w Windows, wybierz „Zapisz obecny układ...” i wpisz nazwę. Powtórz to dla następnego układu.

| Skrót | Co robi |
| --- | --- |
| `Ctrl+Alt+1` do `Ctrl+Alt+9` | przełącza na profil (każdy nowy profil dostaje następny wolny) |
| `Ctrl+Alt+0` | włącza wszystkie ekrany |
| `Ctrl+Alt+Shift+0` | wyłącza wszystkie monitory (tylko gdy skrót jest aktywny) |
| `Enter` / `Esc` podczas odliczania | zostawia nowy układ / przywraca poprzedni |

To skróty domyślne. Zmienisz je albo usuniesz w oknie, w zakładce „Skróty”.

| Polecenie | Co robi |
| --- | --- |
| `screenry --save <nazwa>` | zapisuje obecny układ jako profil |
| `screenry --profiles` | pokazuje profile |
| `screenry --apply <nazwa>` | przełącza na profil |
| `screenry --restore-all` | włącza wszystkie podłączone monitory |
| `screenry --displays` | pokazuje podłączone monitory, niczego nie zmienia |
| `screenry --report` | wypisuje raport diagnostyczny |

Profile to pliki tekstowe w `%APPDATA%\Screenry\profiles`. Zawierają numery seryjne Twoich monitorów, więc zastanów się,
zanim je komuś wyślesz. „Eksportuj...” w oknie pomija je, chyba że wybierzesz drugi typ pliku. Profil zaimportowany
bez nich prosi o potwierdzenie przy każdym przełączeniu, a dwóch monitorów tego samego modelu nie da się odróżnić.
„Uruchamiaj razem z Windows” uruchamia `screenry.exe` z miejsca, w którym teraz leży, więc najpierw przenieś go do
stałego folderu. Dziennik jest w `%LOCALAPPDATA%\Screenry` i nie zawiera numerów seryjnych.

## Coś nie działa?

- Któryś ekran zostaje ciemny: naciśnij `Ctrl+Alt+0`, żeby włączyć wszystkie ekrany.
- Zgłoś problem na <https://github.com/9Erza/Screenry/issues>. W oknie, w zakładce „Ustawienia”, wybierz „Raport diagnostyczny...”
  (albo uruchom `screenry --report > raport.txt`) i dołącz ten plik. Jest w nim kompilacja Windows, karta graficzna,
  monitory, profile i ostatnie wiersze dziennika, bez numerów seryjnych monitorów. Są w nim nazwy Twoich profili, więc
  przeczytaj go przed wysłaniem. Raport jest po angielsku.
- Problemy z bezpieczeństwem: zobacz [SECURITY.pl.md](SECURITY.pl.md).

Aby usunąć Screenry: zainstalowaną wersję usuniesz w Windows, w „Zainstalowanych aplikacjach”. Przy pliku przenośnym
odznacz „Uruchamiaj razem z Windows”, wybierz „Zakończ” i skasuj plik. Profile zostają w `%APPDATA%\Screenry`,
a dziennik w `%LOCALAPPDATA%\Screenry`; skasuj je ręcznie, jeśli ich nie chcesz.

## Budowanie ze źródeł

Potrzebujesz [Rusta](https://rustup.rs) i narzędzi C++ z Visual Studio (Build Tools).

```powershell
git clone https://github.com/9Erza/Screenry.git
cd Screenry
cargo build --release
.\target\release\screenry.exe
```

## Znane ograniczenia

- Nie da się jeszcze zapisać powielonych ekranów (ten sam obraz na dwóch monitorach). Screenry o tym mówi.
- Profil nie obejmuje HDR, urządzeń dźwiękowych ani rozmiaru tekstu (DPI).
- Każdy monitor z profilu musi być podłączony, także ten, który profil wyłącza.
- Dwa monitory tego samego modelu bez numerów seryjnych muszą zostać w tych samych gniazdach.
- W sesji pulpitu zdalnego niczego nie zmienia.

## Plany

| Kiedy | Co |
| --- | --- |
| Teraz | Poprawki z Twoich zgłoszeń; testy na innym sprzęcie |
| 1.0 | **Reguły:** profil dla gry, stacji dokującej albo podłączonego monitora i powrót po wszystkim; „uruchom z profilem”; Microsoft Store i winget |
| Później | **Dźwięk w profilu:** głośniki i mikrofon razem z ekranami albo profil tylko z dźwiękiem |
| Po 1.0 | **macOS** i być może **Linux**, z funkcjami, na które te systemy pozwalają |

Najpierw Windows 11. Projekt i etapy są w [docs/PLAN.md](docs/PLAN.md) (po angielsku). To plany, nie obietnice.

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
