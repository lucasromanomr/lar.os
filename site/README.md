# LarOS project website

The public site introduces LarOS, shows the interface, and directs visitors
to platform downloads and guides. The site uses static HTML, CSS, and
JavaScript, with English and Brazilian Portuguese content.

[Live website](https://larosapp.lucasromano.me/) ·
[Live blog](https://larosapp.lucasromano.me/blog/) ·
[Live release notes](https://larosapp.lucasromano.me/releases.html)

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
a change. Merging does not publish the site. After a change in `site/`,
including Portuguese release notes, the owner runs this from an up-to-date
checkout of `main`:

```sh
npx wrangler deploy --config site/wrangler.jsonc
```
