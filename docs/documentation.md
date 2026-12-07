# How this documentation is made

This documentation follows the [Diátaxis](https://diataxis.fr) framework: **tutorials** teach by doing, **how-to guides** solve particular tasks, the **reference** lists facts, and the **explanation** gives background. Its sources are the Markdown files in `docs/` of the repository; [MkDocs](https://www.mkdocs.org) with the Material theme makes the website.

## Build the website

```sh
scripts/docs-serve.sh             # preview at http://127.0.0.1:8000/fabelica/, rebuilt on every change
                                  # (the first time it makes .venv with MkDocs)
.venv/bin/mkdocs build --strict   # the site in site/
python3 scripts/check-docs.py site
```

The app brings the built site along: ++f1++, the book in the toolbar and **Help › fabelica Manual** open it in the browser, served by the app on this computer alone (127.0.0.1, read only: from disk, Safari loads no styles from `../assets` and drops a page's `#…`), so it works offline (the `offline` plugin makes search work from `file://` too). A part's properties link to its entry in the library's reference, an example's to its page. `scripts/macos-release.sh` builds it into the app; a development build opens the source tree's `site/`.

`check-docs.py` checks that every picture and link resolves, that every picture is used, and that the built site fetches nothing from third parties (no web fonts, no scripts from elsewhere). CI runs the same.

## Publish the website

The site is served by GitHub Pages from the branch `gh-pages`, which only ever holds the built site:

```sh
.venv/bin/mkdocs gh-deploy --strict    # builds, commits the site to gh-pages and pushes it
```

It is at <https://fab21-hochschule-dusseldorf.github.io/fabelica/> a minute later.

## Screenshots

Every picture comes from the real app, played by a **scene**: `docs/scenes/<name>.js` drives a development build of fabelica as a user would, pressing keys, clicking the schematic and filling in dialogs, and every `shot(id)` saves a picture of the window as `docs/img/<name>/<id>.png`.

```sh
scripts/docs-shots.sh                    # every scene (macOS)
scripts/docs-shots.sh first-circuit      # one
```

A scene is a function of `app`:

```js
export default async function (app) {
  await app.theme("light");
  await app.key("r");                    // a key, as pressed on the schematic
  await app.click([192, 48]);            // a click at a schematic point
  await app.doubleClick([224, 128]);     // edit the part there
  await app.fill("Value", "100n");       // a field of the open dialog, by its label
  await app.ok();
  await app.key("Enter", { metaKey: true });
  await app.shot("01-run");              // docs/img/<scene>/01-run.png
}
```

Other helpers: `move`, `rightClick`, `type` (into a field by selector), `press` (a button, tab or menu item by its text), `clickAt` and `menuAt` (an element by selector), `load` (a schematic as items, saved in the scene's own folder), `example` (one of the app's examples), `command` (a menu bar command by its id), `setPlot` (cursors, zoom), `useS` (the app's state) and `invoke` (a backend command). See `src/scenes.ts`.

With pngquant installed, the pictures are stored with a palette of their own, a quarter of the size. The app runs under its own identifier, so the installed app's settings and recovery files are not touched, and git commits a scene makes are signed by *fabelica docs*. Change the app, run the scenes again, and the pictures are current.

A scene stops at its first failure: a step that throws (a button it does not find), a picture that cannot be taken, or a window that draws nothing for 20 seconds (hidden, or behind a locked screen), so that no picture shows a state from before. `docs-shots.sh` then names the scene and what failed, keeps the window as it was in `ERROR.png` where it can be taken, and exits with 1. The scene's folder holds only what it took before: run it again, or put the old pictures back with git.

## Videos

The circuit tutorials and the model predictive controller's are also narrated videos, shown on their pages (the circuit ones published on YouTube too):

```sh
OPENROUTER_API_KEY=… nix shell nixpkgs#ffmpeg -c scripts/docs-video.py docs/tutorial/*.md   # into build/videos/
```

Each picture of the page is shown while the text that follows it is spoken; the page's title and the text before the first picture are spoken over the first one. Code, tables and notes are not spoken, so a page can say more than its video; a heading is spoken only where its section has text before the next picture, such as the closing summary. The spoken text is in the video as subtitles and beside it as an `.srt` file.

The narrator is George of ElevenLabs v4, through [OpenRouter](https://openrouter.ai)'s text-to-speech models (`--model` and `--voice` choose another ; the models and their voices: `https://openrouter.ai/api/v1/models?output_modalities=speech`). Each text is spoken once and kept in `build/videos/.speech/`, so building a video again costs nothing unless its text changed. Without a key the script falls back to macOS `say` or espeak-ng, which sound far worse.

The site serves the videos itself, so watching one sends nothing to a third party: `scripts/docs_hooks.py` copies them from `build/videos/` into the built site, with their subtitles as WebVTT, and `mkdocs gh-deploy` refuses to publish a page whose video is missing. They are not in git. After a tutorial changes, make its video again, upload it to YouTube in place of the old one, and put the new link into the page's *As a video* box.

So write a tutorial as pictures, each followed by a short paragraph that says what to do and what you see.
