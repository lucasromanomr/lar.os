# LarOS project website

The public site introduces LarOS, shows the interface, and directs visitors
to platform downloads and guides. The site uses static HTML, CSS, and
JavaScript, with English and Brazilian Portuguese content.

[Live website](https://lucasromanomr.github.io/lar.os/) ·
[Live blog](https://lucasromanomr.github.io/lar.os/blog/) ·
[Live release notes](https://lucasromanomr.github.io/lar.os/releases.html)

| File | Role |
| --- | --- |
| [`index.html`](index.html) | Home page, feature overview, screenshots, and install links. |
| [`releases.html`](releases.html) and [`releases.js`](releases.js) | Release notes and links to published packages. |
| [`blog/`](blog/README.md) | Blog index and individual posts. |
| [`assets/`](assets/) | Site images and other static assets. |

## Preview and publish

From the repository root, run the following and open
`http://127.0.0.1:4174/` in a browser.

```sh
python3 -m http.server 4174 --bind 127.0.0.1 --directory site
```

Check both languages, the phone layout, and relative links before sending
a change. The [Pages workflow](../.github/workflows/pages.yml) publishes
`site/` on pushes to `main` that change the site.
