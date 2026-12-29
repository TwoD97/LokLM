export const guides = {
  de: {
    architecture: [
      ['Die Bibliothek liest den Text ein', 'In der nativen Version verbindet Tauri die Oberfläche mit dem Rust-Code für die Dokumentverarbeitung. Beim Import zerlegt LokLM den Text in Abschnitte und ordnet sie der jeweiligen Datei im Arbeitsbereich zu.'],
      ['Die Suche wählt Textstellen aus', 'Für die Frage nach der Eröffnung durchsucht LokLM die ausgewählten Dokumente. Die Stichwortsuche findet Begriffe wie „Eröffnung“. Mit einem geladenen Embedding-Modell kann die Suche auch verwandte Formulierungen berücksichtigen.'],
      ['Das Modell formuliert eine Antwort', 'Das Sprachmodell erhält die Frage und passende Abschnitte. Öffne eine Quellenangabe, um die gespeicherte Textstelle zu lesen. Wurde der Plan inzwischen geändert, vergleiche ihn mit der aktuellen Datei.'],
    ],
    privacy: [
      ['Lokale Verarbeitung', 'Wenn du lokale Modelle nutzt, bleiben deine Fragen und Textstellen auf dem Rechner. Für die Einrichtung lädst du Modelldateien herunter. Du brauchst dafür kein Cloud-Konto bei LokLM.'],
      ['Externe Modelle', 'Für einen externen Ollama-Server gibst du die Adresse ausdrücklich frei. Prüfe jede Funktion einzeln. Schon beim Erstellen von Embeddings können Dokumentabschnitte an den ausgewählten Server gehen.'],
      ['Zugriff auf Dateien', 'Der Tresor schützt die darin gespeicherten Daten. Originale, Exporte und Sicherungskopien brauchen eigenen Schutz. Kläre vor dem Import personenbezogener Daten, wer sie wofür verarbeiten darf und wann du sie löschst. Die lokale Verarbeitung allein garantiert keine DSGVO-Konformität.'],
    ],
    benchmarks: [
      ['Einen Vergleich vorbereiten', 'Das ist eine Anleitung zum eigenen Test. Für die native Version veröffentlichen wir hier keine gemessenen Leistungswerte. Notiere App-Version, Modell, GPU, freien Speicher und die ausgewählten Dateien.'],
      ['Fundstellen zählen', 'Formuliere zehn Fragen zu deinen Dokumenten. Schreibe vorher die richtige Stelle für jede Frage auf. Zähle danach, wie oft eine Quellenangabe zu dieser Stelle führt und wie oft die Antwort inhaltlich stimmt.'],
      ['Wartezeit messen', 'Miss die Zeit von der Frage bis zum ersten Wort und bis zur vollständigen Antwort. Wiederhole die Frage bei geladenem Modell. Halte den ersten Durchlauf getrennt fest, weil das Laden Zeit kostet.'],
    ],
  },
  en: {
    architecture: [
      ['The library reads the file', 'In the native app, Tauri connects the interface to document processing code written in Rust. On import, LokLM splits the text into passages and links each one to its file in the workspace.'],
      ['Search selects passages', 'When you ask about the opening date, LokLM searches the documents you selected. Keyword search can find “opening”. With an embedding model loaded, search can also pick up related wording.'],
      ['The model drafts an answer', 'The language model receives the question and relevant passages. Open a citation to read the indexed text. If the plan has changed since import, compare it with the current file.'],
    ],
    privacy: [
      ['Local processing', 'With local models, questions and passages stay on your computer. Setup downloads model files. You can work without a LokLM cloud account.'],
      ['External models', 'You explicitly approve the address of an external Ollama server. Review each function separately. Document passages may reach the selected server as early as the embedding step.'],
      ['File access', 'The vault protects the data stored inside it. Protect originals, exports and backups separately. Before importing personal data, establish who can use it, for what purpose and when to delete it. Local processing alone cannot guarantee GDPR compliance.'],
    ],
    benchmarks: [
      ['Set up a comparison', 'This is a guide to running your own test. We have no published native performance figures here. Record the app version, model, GPU, free memory and files you select.'],
      ['Count the right passages', 'Write ten questions about your files. Record the expected passage for each one in advance. Count how often a citation takes you there and how often the answer itself is correct.'],
      ['Measure waiting time', 'Time the first word and the complete answer separately. Repeat with the model already loaded. Keep the first run separate so you can see the cost of loading the model.'],
    ],
  },
}
