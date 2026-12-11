import assert from "node:assert/strict";
import { renderMarkdown } from "../site/releases.js";

assert.equal(renderMarkdown("<script>alert(1)</script>"), "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>");
assert.equal(renderMarkdown("[unsafe](javascript:alert(1))"), "<p>[unsafe](javascript:alert(1))</p>");
assert.equal(
  renderMarkdown('[LarOS](https://example.com/?a="b"&c=d)'),
  '<p><a href="https://example.com/?a=&quot;b&quot;&amp;c=d">LarOS</a></p>',
);
assert.equal(
  renderMarkdown("## Install\n\n- **Try `lar`**\n- Another item\n\n```sh\nprintf '<hi>'\n```"),
  "<h4>Install</h4>\n<ul><li><strong>Try <code>lar</code></strong></li><li>Another item</li></ul>\n" +
    "<pre><code>printf &#39;&lt;hi&gt;&#39;</code></pre>",
);

console.log("Site Markdown checks passed.");
