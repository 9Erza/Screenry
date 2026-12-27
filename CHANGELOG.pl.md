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
