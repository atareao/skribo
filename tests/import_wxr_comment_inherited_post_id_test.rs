//! Test que el parser del WXR asigna el `post_id` del ítem al comments
//! que no tienen un `wp:comment_post_id` explícito.
//!
//! Bug: el parser lee el `post_id` solo del `<wp:comment_post_id>` pero el estándar
//! WXR de WordPress no emite este tag; los comments van anidados dentro de su `<item>`
//! y su post es el `<wp:post_id>` del ítem.
//!
//! Fix esperado: al cerrar el `<item>`, si `comment.post_id` está vacío, asignarle
//! el `post_id` del ítem. Mantener el soporte de `wp:comment_post_id` si viniese.

use skribo::import::wxr::parse_wxr_bytes;

#[test]
fn comment_sin_comment_post_id_hereda_post_id_del_item() {
    // WXR con un ítem con post_id=901 y un comment anidado SIN wp:comment_post_id.
    // El comment debe heredar el post_id=901 del ítem.
    let wxr = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:wp="http://wordpress.org/export/1.2/">
  <channel>
    <title>Test heredance</title>
    <item>
      <title>Post sin comment_post_id</title>
      <link>https://example.com/test/</link>
      <content:encoded><![CDATA[<p>Contenido</p>]]></content:encoded>
      <wp:post_name>test-post</wp:post_name>
      <wp:status>publish</wp:status>
      <wp:post_type>post</wp:post_type>
      <wp:post_id>901</wp:post_id>
      <wp:post_date>2020-01-01 10:00:00</wp:post_date>
      <wp:comment>
        <wp:comment_id>1001</wp:comment_id>
        <wp:comment_author><![CDATA[Tester]]></wp:comment_author>
        <wp:comment_author_email>test@example.com</wp:comment_author_email>
        <wp:comment_date>2020-01-02 11:00:00</wp:comment_date>
        <wp:comment_content><![CDATA[<p>Comentario sin comment_post_id.</p>]]></wp:comment_content>
        <wp:comment_approved>1</wp:comment_approved>
        <wp:comment_parent>0</wp:comment_parent>
      </wp:comment>
    </item>
  </channel>
</rss>"#;

    let items = parse_wxr_bytes(wxr.as_bytes())
        .expect("debe parsear el WXR con comment sin comment_post_id");

    assert_eq!(items.len(), 1, "un ítem del WXR");

    let item = &items[0];
    assert_eq!(item.post_id, "901");
    assert_eq!(item.comments.len(), 1, "un comment del ítem");

    let comment = &item.comments[0];
    assert_eq!(comment.comment_id, "1001");
    // Aquí está el fix: el comment debe tener post_id=901 heredado del ítem,
    // no vacío (el tag wp:comment_post_id no está en el XML).
    assert_eq!(
        comment.post_id, "901",
        "el comment debe heredar el post_id del ítem (901), no vacío"
    );
}

#[test]
fn comment_con_comment_post_id_preserva_el_explicito() {
    // WXR con un ítem con post_id=1001 y un comment CON wp:comment_post_id=2002.
    // El comment debe preserva su post_id=2002 explícito, no heredar.
    let wxr = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:wp="http://wordpress.org/export/1.2/">
  <channel>
    <title>Test explícito preserva</title>
    <item>
      <title>Post con comment_post_id explícito</title>
      <link>https://example.com/test/</link>
      <content:encoded><![CDATA[<p>Contenido</p>]]></content:encoded>
      <wp:post_name>test-post-2</wp:post_name>
      <wp:status>publish</wp:status>
      <wp:post_type>post</wp:post_type>
      <wp:post_id>1001</wp:post_id>
      <wp:post_date>2020-01-01 10:00:00</wp:post_date>
      <wp:comment>
        <wp:comment_id>2001</wp:comment_id>
        <wp:comment_post_id>2002</wp:comment_post_id>
        <wp:comment_author><![CDATA[Otro Tester]]></wp:comment_author>
        <wp:comment_date>2020-01-02 11:00:00</wp:comment_date>
        <wp:comment_content><![CDATA[<p>Comentario con comment_post_id explícito.</p>]]></wp:comment_content>
        <wp:comment_approved>1</wp:comment_approved>
        <wp:comment_parent>0</wp:comment_parent>
      </wp:comment>
    </item>
  </channel>
</rss>"#;

    let items = parse_wxr_bytes(wxr.as_bytes())
        .expect("debe parsear el WXR con comment con comment_post_id");

    let comment = &items[0].comments[0];
    // El comment debe preserva su post_id explícito (2002), no heredar del ítem (1001).
    assert_eq!(
        comment.post_id, "2002",
        "el comment debe preserva su wp:comment_post_id explícito (2002)"
    );
}

#[test]
fn comment_post_id_post_id_aparece_después_del_comments() {
    // WXR donde el <wp:post_id> aparece DESPUÉS de los comments (order invetido
    // pero válido en XML). El fix debe rellena el post_id al cerrar el ítem.
    let wxr = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:wp="http://wordpress.org/export/1.2/">
  <channel>
    <title>Test order invetido</title>
    <item>
      <title>Post con post_id después del comments</title>
      <link>https://example.com/test/</link>
      <content:encoded><![CDATA[<p>Contenido</p>]]></content:encoded>
      <wp:post_name>test-post-3</wp:post_name>
      <wp:status>publish</wp:status>
      <wp:post_type>post</wp:post_type>
      <wp:comment>
        <wp:comment_id>3001</wp:comment_id>
        <wp:comment_author><![CDATA[Terder]]></wp:comment_author>
        <wp:comment_date>2020-01-02 11:00:00</wp:comment_date>
        <wp:comment_content><![CDATA[<p>Comentario antes del post_id.</p>]]></wp:comment_content>
        <wp:comment_approved>1</wp:comment_approved>
        <wp:comment_parent>0</wp:comment_parent>
      </wp:comment>
      <wp:post_id>3002</wp:post_id>
      <wp:post_date>2020-01-01 10:00:00</wp:post_date>
    </item>
  </channel>
</rss>"#;

    let items = parse_wxr_bytes(wxr.as_bytes())
        .expect("debe parsear el WXR con post_id después del comments");

    let comment = &items[0].comments[0];
    // El fix debe rellena el post_id del ítem (3002) al cerrar el <item>,
    // no quedar vacío.
    assert_eq!(
        comment.post_id, "3002",
        "el comment debe rellena el post_id del ítem (3002) al cerrar el <item>"
    );
}
