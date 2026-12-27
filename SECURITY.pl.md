# Bezpieczeństwo

[English](SECURITY.md) · [**Polski**](SECURITY.pl.md)

Screenry zmienia obraz na wszystkich podłączonych ekranach, więc błąd może zostawić kogoś bez działającego
monitora. Poniższe zasady obowiązują przy każdej zmianie kodu, a odstępstwo wymaga wyraźnej zgody właściciela.

## Zgłaszanie luk

Skorzystaj z **prywatnego zgłaszania luk na GitHubie** (karta Security → *Report a vulnerability*) zamiast
publicznego zgłoszenia.

## 1. Przełączanie układów

1. Przed każdą zmianą zapisz obecny układ na dysku.
2. Dopasuj monitory do profilu. Niepewne dopasowanie nigdy nie jest stosowane automatycznie.
3. Przed zmianą sprawdź układ w systemie. Nieudane sprawdzenie niczego nie zmienia.
4. Zastosuj układ, odczytaj wynik i porównaj. Inny wynik oznacza powrót do poprzedniego układu.
5. Nowy lub zmieniony profil trzeba potwierdzić. Brak odpowiedzi przez 15 sekund przywraca poprzedni układ.
6. Na stałe w systemie zapisywany jest tylko potwierdzony układ.

Dodatkowo:

- Ostatni działający ekran nigdy nie jest wyłączany.
- Skrót awaryjny włącza wszystkie podłączone monitory.
- Naraz trwa tylko jedno przełączanie. Zmiany wywołane przez Screenry nie uruchamiają reguł.
- Ręczne przełączenie zawsze wygrywa z regułą.
- W sesji zdalnej Screenry niczego nie zmienia i podaje powód.

## 2. Dostęp do systemu

- Tylko publiczne, udokumentowane API systemu. Wszystko inne to opcja eksperymentalna, oznaczona i domyślnie wyłączona.
- Bez praw administratora, sterowników, usług i wstrzykiwania kodu.
- Reguły mogą odczytać nazwę i ścieżkę programu. Nigdy jego pamięć, tytuły okien ani to, co wpisujesz.

## 3. Dane i sieć

- Bez konta i telemetrii. Bez sieci, chyba że użytkownik kliknie sprawdzanie aktualizacji.
- Profile zostają na komputerze. Numery seryjne monitorów są ukryte w raportach i pomijane w eksporcie, chyba że
  użytkownik zdecyduje inaczej.
