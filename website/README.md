# Windows Stats website

Static product site for the open-source Windows Stats project ("Analog" design). Application source and releases are managed separately on the default branch.

## Publishing to Cloudflare Pages

The source lives in `website/` on the `website` branch of `husodrn46/windows-stats`. The existing Cloudflare Pages project `windows-stats` uses Direct Upload. Updating this branch alone does not publish the site. The production environment is labelled `main` in Pages. There is no need to change the application's Git branch.

1. Test the site locally, including the version and direct download link.
2. Zip the **contents** of `website/` with `index.html`, `_headers`, the two CSS files, the two JS files, `assets/` and `fonts/` at the archive root. Exclude this README.
3. In the existing `windows-stats` Pages project, use **Create deployment** and select **Production**. Upload the ZIP and check the file list before choosing **Save and deploy**.
4. Verify the result at [windows-stats.husodrn46.com](https://windows-stats.husodrn46.com/) in both Turkish and English.

No build command, package manager or environment variables are needed.

## Files
- `index.html`, `base.css`, `site.js`: content, layout, Turkish/English toggle (`?lang=en`), download dialog, screenshot gallery.
- `analog.css`, `analog.js`: the Analog look and the interactive demo device (sample numbers; the visitor's computer is never read).
- `assets/`: screenshots from the project's `docs/images` (Turkish interface), logo, licence.
- `fonts/`: web fonts with their OFL licences.

Plain HTML, CSS and JavaScript: no build step or package manager. Open `index.html` through a local static server to test it.

## Testing the demo
Choose CPU, RAM, DISK or NET and open Panel to view the matching screenshot. The dial follows a drag or a tap, and accepts the arrow keys. The four sample intervals are 0.5, 1, 2 and 5 seconds. Animation pauses while the demo is off screen or a dialog is open. With reduced motion enabled the demo starts paused.

Use the arrow keys to switch between panels in the viewer. Tap a screenshot to zoom at that point. Test both languages at phone and desktop widths before publishing.

## Releases
When the download dialog opens, the site asks GitHub Releases for the latest version and links its ZIP. The version and ZIP link in `index.html` remain available if that request fails or returns an older version. Update both when promoting a new release. The WinGet catalogue may lag behind.
