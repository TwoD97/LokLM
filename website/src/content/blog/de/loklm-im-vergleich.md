---
title: 'LokLM im Vergleichstest mit Electron'
description: 'Warum im übersetzten Prüfbericht plötzlich Berlin vorkam und wie die native Version im Chat die richtige Quelle für die falsche Stadt fand.'
lang: 'de'
translationKey: 'rust-tests'
pubDate: 2026-12-29
tags: ['lokale-ki', 'forschung', 'architektur']
---

Erst Wien, dann Hamburg, Dresden, Tallinn, Porto und Lyon. Für jede Stadt fragten wir im Chat einen Einsatzcode ab. Später wollten wir wissen, wie der Code für die erste Stadt im Gespräch lautete. Die native Version von LokLM antwortete mit **ALPHA-47** und lieferte eine Quelle dazu. In der stand tatsächlich ALPHA-47. Nur ging es dort um Berlin.

Mit Electron v0.7.4 bekamen wir für dieselbe Rückfrage die richtige Antwort, **BETA-60**. Beide Kürzel haben wir für den Test erfunden. Gerade deshalb lässt sich gut prüfen, ob die Antwort zum Dokument passt.

## Wie wir die beiden Versionen vergleichen

Für den Vergleich bauen wir die Electron-App aus dem Quellcode von v0.7.4. Bei einem Test wie dem Umbenennen eines Arbeitsbereichs bekommt jede App eine eigene Kopie desselben verschlüsselten Testkontos. Wir ändern den Namen und starten die App neu. Ist der Name noch da? Lässt sich das bisherige Dokument wiederfinden? Dafür brauchen wir kein Sprachmodell.

Für die Beispiele aus Chat und Übersetzung haben wir mit künstlich erstellten Dokumenten auf einer einzelnen RTX 5090 und mit Qwen3.5-4B Q4_K_M gearbeitet.

Bei der Rückfrage nach Wien liegt der Unterschied schon in der Suche. Auf diesem Rechner kann Electron die Rückfrage mithilfe des Sprachmodells in eine eigenständige Suchanfrage umformulieren. Die native Version arbeitet mit Stichwörtern. In der Suchanfrage stand noch „the first city I asked about“. Der Name Wien fehlte. Das Problem ist noch offen.

## Wenn die Vorlage falsch liegt

In einem Arbeitsbereich liegt eine Notiz über Berlin. Du lässt ihn offen und wählst zum Übersetzen einen Prüfbericht über eine Brücke aus einem anderen Arbeitsbereich aus.

Bei Electron stimmte die Dateiliste im Auswahldialog. Auch der Name der gespeicherten Übersetzung passte zum Prüfbericht. Im Text stand dann, dass Berlin die Hauptstadt ist. Electron hatte den Inhalt aus dem gerade geöffneten Arbeitsbereich geholt. Die native Version liest aus dem Arbeitsbereich, den du im Dialog auswählst.

Hätten wir die Übereinstimmung mit Electron zum einzigen Maßstab gemacht, hätten wir hier einen Fehler nachgebaut.

## Was wir schon korrigiert haben

Im nativen Chat standen mitten in der Antwort interne Kennungen für Dokument und Textstelle. Über den gespeicherten Quellen blieb die Überschrift auf Englisch. Beides haben wir behoben. Ob der [Beleg zur Frage passt](/blog/pdf-mit-ki-quellen-pruefen), musst du weiter prüfen.

## Wann wir bewusst abweichen

Angenommen, eine Antwort verweist auf eine Textstelle, die das Modell für diese Frage gar nicht bekommen hat. Electron zeigt in diesem Fall die interne Kennung ohne Warnung an. Die native Version kennzeichnet die Antwort als unvollständig.

Das klingt nach einer Lösung für den Fall mit Wien. Die Prüfung beantwortet aber nur eine engere Frage. War der Beleg unter den Textstellen, die wir dem Modell vorgelegt haben? Wenn die Suche schon den Abschnitt über Berlin geliefert hat, kann der Verweis gültig sein und die Antwort trotzdem falsch.

Beim Vergleich halten wir deshalb die Frage, die erwartete Angabe und die angezeigten Belege getrennt fest. Mit dem Code allein hätten wir zwar gesehen, dass etwas schiefging. Erst mit der Textstelle lässt sich nachvollziehen, wie aus Wien Berlin wurde.

Die native Version ist noch nicht veröffentlicht und läuft aktuell nur auf Karten der RTX-50-Serie. Im nächsten Beitrag geht es um die [Wartezeit bei Quiz und Chat](/blog/quiz-und-chat-beschleunigen).
