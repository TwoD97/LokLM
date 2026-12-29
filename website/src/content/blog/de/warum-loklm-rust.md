---
title: 'Warum wir LokLM in Rust neu schreiben'
description: 'Was beim Öffnen einer Quelle passiert, wo Electron uns Arbeit abnimmt und was sich für dich in der nativen Version von LokLM ändert.'
lang: 'de'
translationKey: 'rust-intro'
pubDate: 2026-12-29
tags: ['lokale-ki', 'architektur', 'datenschutz']
---

Du klickst unter einer Antwort auf eine Quellenangabe. Inzwischen hast du das PDF durch eine korrigierte Fassung ersetzt. Der Dateiname stimmt noch, die Seitenzahl auch. Welchen Text hat das Modell gelesen?

An dieser Stelle treffen sich fast alle Teile von LokLM. Der Chat hat eine Textstelle gespeichert. Der Arbeitsbereich weiß, zu welchem Dokument sie gehört. Die Vorschau braucht Zugriff auf eine Datei auf deinem Rechner. Und während sie die Seite lädt, kannst du LokLM sperren.

## Was Electron gut kann

In der bisherigen Version bauen wir die Oberfläche mit React. Über Electron kann sie eine Datei auswählen und mit Diensten sprechen, die außerhalb des Fensters laufen. So kann etwa ein eigener Prozess das Sprachmodell geladen halten und nach und nach Text ans Fenster schicken.

Auch das Sprachmodell läuft schon in dieser Version in nativem Code. Die Anbindung an llama.cpp gibt es für Node.js. Wer allein vom Wechsel zu Rust schnellere Antworten erwartet, übersieht diesen Teil.

Wie sinnvoll die Trennung ist, haben wir beim PDF-Import erlebt. Ein ganzes Buch zu zerlegen beschäftigte früher den Hauptprozess so lange, dass er für andere Aufgaben kaum Zeit hatte. In der Electron-Version übernimmt das inzwischen ein eigener Prozess. Er verwaltet auch die Modelle, die Antworten schreiben, Texte in Vektoren umrechnen und Fundstellen bewerten.

## Wo der Umbau ansetzt

Verfolge einmal den Weg einer Anfrage zurück. Der Modellprozess schickt eine Nachricht an den Hauptprozess. Von dort geht es über die Schnittstelle zum Fenster. Jeder Beteiligte muss zuordnen können, zu welcher Anfrage eine Antwort gehört. Nach einer Sperre darf ein verspätetes Ergebnis den alten Inhalt nicht wieder ins Fenster holen.

Wir ziehen die Regeln für Sitzungen, gespeicherte Daten und den Zugriff auf Quellen in einem Rust-Kern zusammen. So können wir etwa mit einer Testdatenbank prüfen, ob eine Quelle zur gespeicherten Fassung gehört, ohne dafür die Oberfläche zu starten. Die Grenze zum Fenster bleibt. Wie sie funktioniert, zeigt der [Weg einer PDF-Seite durch die App](/blog/loklm-architektur).

## Warum Rust auf beiden Seiten?

Nehmen wir an, du sperrst LokLM und entsperrst es gleich wieder. Jetzt kommt das Ergebnis einer alten Anfrage an. Ist der Arbeitsbereich offen? Ja. Gehört die Anfrage zur laufenden Sitzung? Nein.

Im Rust-Kern bekommt jeder Auftrag die Nummer der Sitzung mit auf den Weg. Beim Sperren zählt diese Nummer weiter. Auch wenn du längst wieder am selben Dokument arbeitest, bleibt die alte Nummer ungültig. Im Test können wir sogar prüfen, was passiert, wenn beim Sperren noch ein früherer Versuch läuft, den Tresor zu öffnen.

Die Desktop-App kann den Kern direkt aufrufen. Für die Oberfläche lässt sich Rust zu WebAssembly kompilieren. Damit müssen wir allerdings auch vieles neu bauen, was in der React-Oberfläche längst funktioniert. Dazu gehört etwa, wie sich eine laufende Anfrage abbrechen lässt und was du danach im Chat siehst.

## Was du davon merkst

Beim ersten Einrichten wählst du in der nativen Version selbst die Grafikkarte aus. Beim nächsten Entsperren kann LokLM die gespeicherte Auswahl verwenden. Mit lokal installierten Modellen kannst du weiterhin offline arbeiten. Tresor und Arbeitsbereichsdatenbanken bleiben verschlüsselt. Von der Antwort kommst du zurück zur Textstelle, auch wenn für die Vorschau das passende PDF fehlt.

Die native Version ist noch nicht veröffentlicht. Der aktuelle Windows-Build läuft nur auf Karten der RTX-50-Serie. Bei der [Rückfrage nach der ersten Stadt](/blog/loklm-im-vergleich) finden wir nach der Korrektur wieder Wien und die passende Quelle. Auf die Frage nach Hamburg antworten beide Versionen noch mit dem Code für Wien.

Für Windows und Linux kannst du [LokLM 0.7.5](https://github.com/TwoD97/LokLM/releases/tag/v0.7.5) herunterladen. Diese Version läuft mit Electron. Die Installer für 0.7.4 sind nicht mehr verfügbar.

In dieser Reihe geht es außerdem um [die Wartezeit bei Quiz und Chat](/blog/quiz-und-chat-beschleunigen) und [die Kopie deines Kontos](/blog/konto-kopieren).
