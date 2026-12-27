# Lista zmian

[English](CHANGELOG.md) · [**Polski**](CHANGELOG.pl.md)

Tu są opisane ważne zmiany w Screenry. Układ pliku jest zgodny z
[Keep a Changelog](https://keepachangelog.com/pl/1.1.0/), a numery wersji z
[wersjonowaniem semantycznym](https://semver.org/lang/pl/).

## [Nieopublikowane]

## [0.1.0] - 2026-12-27

### Dodane

- Profile monitorów: zapisz obecny układ (włączone ekrany, rozdzielczość, odświeżanie, obrót, położenie, ekran główny)
  pod nazwą, a potem przełączaj, zmieniaj nazwę, aktualizuj i usuwaj.
- Bezpieczne przełączanie: Windows najpierw sprawdza układ, wynik jest odczytywany po zmianie, a nowy lub zmieniony
  profil trzeba potwierdzić w ciągu 15 sekund. Przełączenie przerwane awarią jest cofane przy następnym uruchomieniu.
- Małe okno (lewy przycisk na ikonie w zasobniku): układanie ekranów przeciąganiem, z magnesem pod Shift; włączanie
  i wyłączanie, wybór głównego, rozdzielczość i odświeżanie. Wyłączone ekrany są pokazane jako przekreślone.
- Własne skróty dla każdego profilu i włączania wszystkich ekranów, nigdy dwa takie same. „Wyłącz wszystkie monitory”
  ma osobny skrót, nieaktywny, dopóki go nie włączysz.
- Menu w zasobniku z profilami, „Cofnij ostatnie przełączenie”, „Włącz wszystkie ekrany” i „Uruchamiaj razem
  z Windows”.
- Eksport i import profili; eksport pomija numery seryjne monitorów, chyba że wybierzesz ich zachowanie.
- Polecenia: `--save`, `--profiles`, `--apply`, `--restore-all`, `--displays`, `--report`.
- Raport diagnostyczny do zgłaszania błędów, bez numerów seryjnych monitorów.
- Polski i angielski. Bez konta, telemetrii i sieci.
- Dwie wersje do pobrania: instalator (dla bieżącego konta, bez praw administratora) i przenośny pojedynczy `.exe`.
