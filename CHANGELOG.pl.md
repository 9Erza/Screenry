# Lista zmian

[English](CHANGELOG.md) · [**Polski**](CHANGELOG.pl.md)

Tu są opisane ważne zmiany w Screenry. Układ pliku jest zgodny z
[Keep a Changelog](https://keepachangelog.com/pl/1.1.0/), a numery wersji z
[wersjonowaniem semantycznym](https://semver.org/lang/pl/).

## [Nieopublikowane]

### Dodane

- `screenry --displays` pokazuje podłączone monitory, także te wyłączone w systemie Windows. Niczego nie zmienia.
- Profile: `screenry --save <nazwa>` zapamiętuje obecny układ monitorów, `--profiles` pokazuje listę profili.
- `screenry --apply <nazwa>` przełącza na profil. Nowy profil trzeba potwierdzić w ciągu 15 sekund, inaczej wraca
  poprzedni układ. Przełączanie przerwane awarią jest cofane przy następnym uruchomieniu.
- `screenry --restore-all` włącza wszystkie podłączone monitory.
- Program w zasobniku systemowym: uruchom `screenry.exe` bez parametrów, zapisz obecny układ i przełączaj profile z menu.
  Nowy lub zmieniony profil pokazuje na każdym ekranie 15-sekundowe odliczanie.
- Skróty: Ctrl+Alt+1 do Ctrl+Alt+9 przełączają na profile w kolejności z menu, Ctrl+Alt+0 włącza wszystkie podłączone
  ekrany.
- „Cofnij ostatnie przełączenie” w menu przywraca układ sprzed przełączenia.
- „Uruchamiaj razem z Windows” w menu w zasobniku.
- Eksport i import profili w oknie ustawień. Eksport pomija numery seryjne monitorów, chyba że wybierzesz ich
  zachowanie.
- Okno ustawień („Ustawienia...” w menu w zasobniku) do przełączania, zmiany nazwy, aktualizacji, eksportu, importu i usuwania profili.
- Raport diagnostyczny do zgłaszania błędów („Raport diagnostyczny...” w oknie ustawień albo `screenry --report`),
  bez numerów seryjnych monitorów.
- Lewy przycisk na ikonie w zasobniku otwiera małe okno (prawy menu): układanie ekranów przeciąganiem, wybór
  głównego, włączanie i wyłączanie, rozdzielczość i odświeżanie.
- „Wyłącz wszystkie monitory” (budzi je mysz albo klawisz) i opcjonalny skrót Ctrl+Alt+Shift+0.
- Własne skróty dla każdego profilu oraz włączania i wyłączania ekranów (zakładka „Skróty”), nigdy dwa takie same.
- Shift przy przeciąganiu ekranu wyrównuje krawędzie, rogi i środki. Wyłączone ekrany są pokazane jako przekreślone.
- Odnośniki do GitHuba autora i Buy Me a Coffee w oknie.
- Wybór języka: jak w Windows, angielski albo polski.
- Jeden delikatny, jasny wygląd okien i menu; przy wysokim kontraście kolory z Windows.
- Dwie wersje do pobrania: instalator (dla bieżącego konta, bez praw administratora) i przenośny pojedynczy `.exe`.
