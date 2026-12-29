---
title: 'Warum ein Quiz fast drei Minuten brauchte'
description: 'Beim Erstellen eines Quiz prüften wir für jedes Token fast das ganze Vokabular. Im Chat verging schon vor dem ersten Wort viel Zeit. So haben wir beides gemessen.'
lang: 'de'
translationKey: 'rust-speed'
pubDate: 2026-12-29
tags: ['lokale-ki', 'hardware', 'architektur']
---

Wie lange dauert es, aus einem Text über ein Wassernetz ein Quiz zu machen? In einem unserer Tests warteten wir fast drei Minuten auf 25 Fragen. Nach einer Änderung an der Token-Auswahl waren dieselben Fragen nach knapp 17 Sekunden fertig.

Alle Zeiten in diesem Beitrag stammen von einer einzelnen RTX 5090 mit Qwen3.5-4B Q4_K_M und künstlich erstellten Dokumenten. Wir vergleichen jeweils zwei Stände der unveröffentlichten nativen Version. Der aktuelle Windows-Build läuft nur auf Karten der RTX-50-Serie. Aus diesen Messungen lässt sich weder ein Vorsprung gegenüber Electron noch eine Wartezeit für deinen Rechner ableiten.

## Wann reicht ein einziger Kandidat?

Eine Quizfrage hat eine feste Form. Zum Fragetext gehören Antwortmöglichkeiten und die Angabe, welche davon stimmt. Eine Grammatik schränkt beim Schreiben ein, welche Textbausteine, die sogenannten Tokens, als Nächstes erlaubt sind.

Unsere erste Fassung ging dafür bei jedem Schritt rund 248.000 Kandidaten durch. Dabei war die Entscheidung oft schon nach einer Prüfung möglich.

Stell dir vor, das Modell gibt einer schließenden Klammer die höchste Punktzahl. Darf die Klammer an dieser Stelle stehen? Wenn ja, gewinnt sie ohnehin. Wir können sie sofort übernehmen. Nur wenn die Grammatik sie verbietet, müssen wir die ganze Liste filtern. Das funktioniert hier, weil wir immer das erlaubte Token mit der höchsten Punktzahl wählen.

## Zwei Texte, zwei Durchläufe pro Text

Wir starteten die Uhr vor der Schätzung des Quizumfangs und stoppten sie, als die fertigen Fragen zurückkamen. Anlegen und Generieren sind also enthalten. Die Dokumente waren schon importiert.

| Quiz | Vorher | Nachher |
| --- | ---: | ---: |
| Wassernetz, Englisch | 161,9 s | 16,5 s |
| Stadtbibliothek, Deutsch | 117,0 s | 12,8 s |

Wir haben die Fragen unabhängig von ihrer Reihenfolge verglichen. Bei allen 44 stimmten Wortlaut, Antwortmöglichkeiten, richtige Antwort, Erklärung und Verweise auf die Textstellen überein.

Das sind Einzelmessungen. Bei einem späteren Test auf derselben RTX 5090 mit Qwen3.5-4B Q4_K_M und denselben künstlichen Dokumenten dauerten die beiden Quizläufe 24,9 und 16,2 Sekunden. Die Nachkommastelle in der Tabelle sagt wenig darüber aus, wie lange der nächste Lauf dauert.

## Wo der Chat Zeit verlor

Im Chat lohnt sich der Blick auf die Zeit, in der du noch gar keinen Text siehst. Ein zweites Modell, der BGE-Reranker, bewertet, wie gut einzelne Fundstellen zur Frage passen. Für jedes Paar aus Frage und Textstelle legten wir einen neuen Rechenkontext an. Electron konnte bereits mehrere Fundstellen mit einem Kontext bewerten.

Jetzt reicht auch bei uns ein Kontext pro Anfrage. Die Textstellen werden weiterhin einzeln bewertet. Außerdem lesen wir beim gewöhnlichen Chat ohne zusätzliche Strafwerte die Punktzahlen direkt aus. So müssen wir für die Auswahl des nächsten Tokens keine eigene Liste mit einem Eintrag pro Token aufbauen. Die Grammatikprüfung beim Quiz bleibt davon getrennt.

## Was die Stoppuhr erfasst

Auf derselben RTX 5090 liefen beide Varianten im selben Prozess mit geladenen Modellen. Wir verwendeten Qwen3.5-4B Q4_K_M und 40 künstliche Textstellen über Stationen. Für die Antwort stand eine feste Eingabe mit zehn Textstellen bereit. Nach je einem Warmlauf folgten sechs Messpaare in wechselnder Reihenfolge. Die Tabelle zeigt die Mediane.

| Messstrecke | Vorher | Nachher |
| --- | ---: | ---: |
| Fundstellen bewerten | 1.359 ms | 206 ms |
| Vom Start der Bewertung bis zum ersten Token | 1.760 ms | 588 ms |
| Ausgabe in Tokens pro Sekunde | 200,38 | 253,22 |

Für die Ausgaberate zählen die 64 Abstände zwischen dem ersten und dem letzten der 65 ausgegebenen Tokens. Die Bewertung aller Fundstellen und der Antworttext samt drei Quellenangaben blieben in jedem Lauf gleich.

Die erste Ausgabe haben wir im Generator gemessen. Die Suche davor, der Aufbau des Gesprächsverlaufs, die Prüfung der fertigen Antwort und die Anzeige im Fenster fehlen in dieser Zeit. Ob die Antwort stimmt, prüfen wir separat. Im [Vergleich mit Electron](/blog/loklm-im-vergleich) klappt die Rückfrage nach Wien inzwischen. Bei Hamburg liegen beide Apps noch falsch.
