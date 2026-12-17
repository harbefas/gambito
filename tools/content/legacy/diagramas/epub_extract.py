"""Walk an EPUB spine; yield (html_name, img_path_in_zip, text_before, text_after_until_next_img)."""
import re, zipfile, posixpath, html as H
from xml.etree import ElementTree as ET


def spine_docs(z):
    opf = next(n for n in z.namelist() if n.endswith(".opf"))
    root = ET.fromstring(z.read(opf))
    ns = {"o": "http://www.idpf.org/2007/opf"}
    man = {i.get("id"): i.get("href") for i in root.find("o:manifest", ns)}
    base = posixpath.dirname(opf)
    return [posixpath.normpath(posixpath.join(base, man[r.get("idref")]))
            for r in root.find("o:spine", ns) if r.get("idref") in man]


def items(epub):
    z = zipfile.ZipFile(epub)
    out = []
    for doc in spine_docs(z):
        if not doc.endswith(("html", "xhtml")):
            continue
        t = z.read(doc).decode("utf8", "replace")
        t = re.sub(r"(?s)<(script|style).*?</\1>", "", t)
        parts = re.split(r'(<img[^>]*?src="([^"]+)"[^>]*>)', t)
        # parts: text, tag, src, text, tag, src, text ...
        texts = parts[0::3]
        srcs = parts[2::3]
        clean = lambda s: re.sub(r"\s+", " ", H.unescape(re.sub(r"<[^>]+>", " ", s))).strip()
        for i, s in enumerate(srcs):
            out.append(dict(doc=doc, img=posixpath.normpath(posixpath.join(posixpath.dirname(doc), s)),
                            before=clean(texts[i]), after=clean(texts[i + 1])))
    return out
