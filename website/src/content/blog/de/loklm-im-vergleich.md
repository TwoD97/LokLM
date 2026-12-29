---
title: 'LokLM im Vergleichstest mit Electron'
description: 'Nach der Korrektur findet LokLM Wien wieder. Warum wir im Vergleich mit Electron auch die Antworten unterwegs prüfen, zeigt die Frage nach Hamburg.'
lang: 'de'
translationKey: 'rust-tests'
pubDate: 2026-12-29
tags: ['lokale-ki', 'forschung', 'architektur']
---

Erst Wien, dann Hamburg, Dresden, Tallinn, Porto, Lyon, Graz und Bremen. Für jede Stadt fragten wir im Chat einen Einsatzcode ab. Später wollten wir wissen, wie der Code für die erste Stadt im Gespräch lautete. Im ersten Test antwortete die native Version von LokLM mit **ALPHA-47** und lieferte eine Quelle dazu. In der stand tatsächlich ALPHA-47. Nur ging es dort um Berlin.

Mit Electron v0.7.4 bekamen wir für dieselbe Rückfrage die richtige Antwort, **BETA-60**. Beide Kürzel haben wir für den Test erfunden. Gerade deshalb lässt sich gut prüfen, ob die Antwort zum Dokument passt.

## Wie wir die beiden Versionen vergleichen

Für den Vergleich bauen wir die Electron-App aus dem Quellcode von v0.7.4. Bei einem Test wie dem Umbenennen eines Arbeitsbereichs bekommt jede App eine eigene Kopie desselben verschlüsselten Testkontos. Wir ändern den Namen und starten die App neu. Ist der Name noch da? Lässt sich das bisherige Dokument wiederfinden? Dafür brauchen wir kein Sprachmodell.

Für die Beispiele aus Chat und Übersetzung haben wir mit künstlich erstellten Dokumenten auf einer einzelnen RTX 5090 und mit Qwen3.5-4B Q4_K_M gearbeitet.

## Wie wir Wien wiederfinden

Der Berliner Code stand in einem anderen Dokument derselben Bibliothek. Für die falsche Antwort musste LokLM also nur die falsche Textstelle finden. Einen Hinweis darauf, dass Inhalte aus einem anderen Chat in die Antwort geraten waren, lieferte der Test nicht.

Die Stichwortsuche hatte ein Problem mit der Formulierung „die erste Stadt, nach der ich gefragt habe“. Das wichtigste Wort fehlte darin. Erst aus dem Gespräch geht hervor, dass es um Wien geht.

Wie in Electron kann das Sprachmodell jetzt auch in der nativen Version die Rückfrage für die Suche umformulieren. Dabei sieht es nur die letzten Fragen. Was passiert, wenn Wien darin gar nicht mehr vorkommt? Bei einem ausdrücklichen Bezug auf den Gesprächsanfang kann die Suche direkt auf deine erste Frage zurückgreifen.

Wir haben das mit sechs Städten auf Deutsch und Englisch geprüft und auf Englisch noch einmal mit acht. In allen drei Fällen nannten beide Apps Wien und **BETA-60**. Auch die Quellenangabe führte jedes Mal zum Dokument über Wien.

## Was bei Hamburg noch schiefgeht

Gleich nach Wien fragten wir nach Hamburg. In allen drei Gesprächen wiederholten beide Apps den Code für Wien. Im Dokument für Hamburg steht **GAMMA-61**. Hätten wir nur die letzte Antwort geprüft, wäre uns dieser Fehler entgangen.

## Wenn die Vorlage falsch liegt

In einem Arbeitsbereich liegt eine Notiz über Berlin. Du lässt ihn offen und wählst zum Übersetzen einen Prüfbericht über eine Brücke aus einem anderen Arbeitsbereich aus.

Bei Electron stimmte die Dateiliste im Auswahldialog. Auch der Name der gespeicherten Übersetzung passte zum Prüfbericht. Im Text stand dann, dass Berlin die Hauptstadt ist. Electron hatte den Inhalt aus dem gerade geöffneten Arbeitsbereich geholt. Die native Version liest aus dem Arbeitsbereich, den du im Dialog auswählst.

Hätten wir die Übereinstimmung mit Electron zum einzigen Maßstab gemacht, hätten wir hier einen Fehler nachgebaut.

## Was wir schon korrigiert haben

Im nativen Chat standen mitten in der Antwort interne Kennungen für Dokument und Textstelle. Über den gespeicherten Quellen blieb die Überschrift auf Englisch. Beides haben wir behoben. Ob der [Beleg zur Frage passt](/blog/pdf-mit-ki-quellen-pruefen), musst du weiter prüfen.

Bei der falschen Antwort zu Hamburg siehst du in der nativen Version noch eine Kennung als einfachen Text. Sie verweist auf eine Stelle, die das Modell für diese Frage gar nicht bekommen hatte. Daher gibt es dafür weder einen anklickbaren Link noch eine gespeicherte Quelle. Die Antwort gilt trotzdem als abgeschlossen.

Deshalb prüfen wir beides. Ist der Verweis gültig? Und belegt die Textstelle die Antwort auf deine Frage? Beim ersten Versuch mit Berlin war der Verweis gültig und die Stadt trotzdem falsch.

Die native Version ist noch nicht veröffentlicht und läuft aktuell nur auf Karten der RTX-50-Serie. Im nächsten Beitrag geht es um die [Wartezeit bei Quiz und Chat](/blog/quiz-und-chat-beschleunigen).
