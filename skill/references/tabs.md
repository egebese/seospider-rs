# Tabs and filters

35 tabs, 433 named filters, 1205 filter keys.
A tab is a filter over the crawl.

## JavaScript

`javascript` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `old_ajax_crawling_scheme_urls` | Uses Old AJAX Crawling Scheme URLs |
| `old_ajax_crawling_meta_fragment_tag` | Uses Old AJAX Crawling Scheme Meta Fragment Tag |
| `title_js_only` | Page Title Only in Rendered HTML |
| `title_js_updated` | Page Title Updated by JavaScript |
| `h1_js_only` | H1 Only in Rendered HTML |
| `h1_js_updated` | H1 Updated by JavaScript |
| `metadescription_js_only` | Meta Description Only in Rendered HTML |
| `metadescription_js_updated` | Meta Description Updated by JavaScript |
| `canonical_js_only` | Canonical Only in Rendered HTML |
| `canonical_mismatch` | Canonical Mismatch |
| `no_index_only_html` | Noindex Only in Original HTML |
| `no_follow_only_html` | Nofollow Only in Original HTML |
| `contains_js_links` | Contains JavaScript Links |
| `contains_js_content` | Contains JavaScript Content |
| `pages_with_blockedresources` | Pages with Blocked Resources |
| `pages_with_js_errors` | Pages with JavaScript Errors |
| `pages_with_js_warnings` | Pages with JavaScript Warnings |
| `pages_with_chrome_issues` | Pages with Chrome Issues |

## H1

`h1` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `missing` | Missing |
| `duplicate` | Duplicate |
| `over_x_characters` | Over {0} Characters |
| `multiple` | Multiple |
| `alt_text_in_h1` | Alt Text in H1 |
| `non_sequential` | Non-Sequential |

## H2

`h2` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `missing` | Missing |
| `duplicate` | Duplicate |
| `over_x_characters` | Over {0} Characters |
| `multiple` | Multiple |
| `non_sequential` | Non-Sequential |

## Internal

`internal` — Internal URLs

| filter | label |
|---|---|
| `all` | All |
| `html` | HTML |
| `javascript` | JavaScript |
| `css` | CSS |
| `images` | Images |
| `media` | Media |
| `fonts` | Fonts |
| `xml` | XML |
| `pdf` | PDF |
| `plugins` | Plugins |
| `other` | Other |
| `unknown` | Unknown |

## External

`external` — External URLs

| filter | label |
|---|---|
| `all` | All |
| `html` | HTML |
| `javascript` | JavaScript |
| `css` | CSS |
| `images` | Images |
| `media` | Media |
| `fonts` | Fonts |
| `xml` | XML |
| `pdf` | PDF |
| `plugins` | Plugins |
| `other` | Other |
| `unknown` | Unknown |

## AMP

`amp` — Internal AMP URLs

| filter | label |
|---|---|
| `all` | All |
| `non_200` | Non-200 Response |
| `missing_non_amp_return_link` | Missing Non-AMP Return Link |
| `missing_canonical_to_non_amp` | Missing Canonical to Non-AMP |
| `non_indexable_canonical` | Non-Indexable Canonical |
| `indexable` | Indexable |
| `non_indexable` | Non-Indexable |
| `missing_amp_tag` | Missing <html amp> Tag |
| `missing_doctype` | Missing/Invalid <!doctype html> Tag |
| `missing_head` | Missing <head> Tag |
| `missing_body` | Missing <body> Tag |
| `missing_canonical` | Missing Canonical |
| `missing_charset` | Missing/Invalid <meta charset> Tag |
| `missing_viewport` | Missing/Invalid <meta viewport> Tag |
| `missing_amp_script` | Missing/Invalid AMP Script |
| `missing_amp_boilerplate` | Missing/Invalid AMP Boilerplate |
| `contains_disallowed_html` | Contains Disallowed HTML |
| `other_validation_errors` | Other Validation Errors |

## Canonicals

`canonicals` — Internal HTML or PDF pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `contains_canonical` | Contains Canonical |
| `self_referencing` | Self Referencing |
| `canonicalised` | Canonicalised |
| `missing` | Missing |
| `multiple` | Multiple |
| `non_indexable_canonical` | Non-Indexable Canonical |
| `conflicting` | Multiple Conflicting |
| `relative` | Canonical Is Relative |
| `unlinked` | Unlinked |
| `invalid_attributes` | Invalid Attribute In Annotation |
| `contains_fragment` | Contains Fragment URL |
| `outside_head` | Outside <head> |

## Content

`content` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `spelling_errors` | Spelling Errors |
| `grammar_errors` | Grammar Errors |
| `near_duplicates` | Near Duplicates |
| `cosine_similarity` | Semantically Similar |
| `low_relevance` | Low Relevance Content |
| `duplicates` | Exact Duplicates |
| `low_content_pages` | Low Content Pages |
| `readability_difficult` | Readability Difficult |
| `readability_very_difficult` | Readability Very Difficult |
| `lorem_ipsum_placeholder` | Lorem Ipsum Placeholder |
| `soft_404_pages` | Soft 404 Pages |

## Custom Extraction

`custom_extraction` — Internal HTML pages with 2xx response

## Custom Search

`custom_search` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |

## Custom JavaScript

`custom_javascript` — Internal HTML pages with 2xx response

## Directives

`directives` — Internal URLs with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `index` | Index |
| `noindex` | Noindex |
| `follow` | Follow |
| `nofollow` | Nofollow |
| `none` | None |
| `noarchive` | NoArchive |
| `nosnippet` | NoSnippet |
| `max_snippet` | Max-Snippet |
| `max_image_preview` | Max-Image-Preview |
| `max_video_preview` | Max-Video-Preview |
| `noodp` | NoODP |
| `noydir` | NoYDIR |
| `noimageindex` | NoImageIndex |
| `notranslate` | NoTranslate |
| `unavailable_after` | Unavailable_After |
| `refresh` | Refresh |

## Analytics

`analytics` — Internal URLs with associated Google Analytics data

| filter | label |
|---|---|
| `all` | All |
| `has_sessions` | Sessions Above 0 |
| `high_bounce_rate` | Bounce Rate Above {0}% |
| `no_ga_data` | No GA Data |
| `non_indexable_with_ga_data` | Non-Indexable with GA Data |
| `orphan_urls` | Orphan URLs |

## Search Console

`search_console` — Internal URLs with associated Google Search Console data

| filter | label |
|---|---|
| `all` | All |
| `clicks_above` | Clicks Above 0 |
| `no_data` | No Search Analytics Data |
| `non_indexable_with_gsc_data` | Non-Indexable with Search Analytics Data |
| `orphan_urls` | Orphan URLs |
| `url_not_on_google` | URL is Not on Google |
| `indexable_url_not_indexed` | Indexable URL Not Indexed |
| `url_on_google_with_issues` | URL is on Google But Has Issues |
| `user_canonical_not_selected` | User-Declared Canonical Not Selected |
| `page_not_mobile_friendly` | Page is Not Mobile Friendly |
| `amp_url_invalid` | AMP URL Invalid |
| `rich_result_invalid` | Rich Result Invalid |

## Hreflang

`hreflang` — Internal pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `containshreflang` | Contains hreflang |
| `non200urls` | Non-200 hreflang URLs |
| `unlinkedurls` | Unlinked hreflang URLs |
| `notusingcanonical` | Not Using Canonical |
| `missingselfreference` | Missing Self Reference |
| `selfreferenceonly` | Self Reference Only |
| `html_lang_mismatch` | Mismatch with HTML Lang Attribute |
| `missingreturnlinks` | Missing Return Links |
| `noncanonicalreturnlinks` | Non-Canonical Return Links |
| `noindexreturnlinks` | Noindex Return Links |
| `inconsistentlanguagereturnlinks` | Inconsistent Language & Region Return Links |
| `incorrectlanguagecodes` | Incorrect Language & Region Codes |
| `multipleentries` | Multiple Entries |
| `missingxdefault` | Missing X-Default |
| `missing` | Missing |
| `outside_head` | Outside <head> |

## Images

`images` — Images with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `over_x_kb` | Over {0} kB |
| `missing_alt_text` | Missing Alt Text |
| `missing_alt_attribute` | Missing Alt Attribute |
| `alt_text_over_x_characters` | Alt Text Over {0} Characters |
| `background_images` | Background Images |
| `incorrectly_sized_image` | Incorrectly Sized Images |
| `missing_size_attributes` | Missing Size Attributes |
| `missing_image_title` | Missing Image Title |

## Link Metrics

`link_metrics` — Internal HTML/PDF pages

| filter | label |
|---|---|
| `all` | All |

## Meta Description

`meta_description` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `missing` | Missing |
| `duplicate` | Duplicate |
| `over_x_characters` | Over {0} Characters |
| `below_x_characters` | Below {0} Characters |
| `over_x_pixels` | Over {0} Pixels |
| `below_x_pixels` | Below {0} Pixels |
| `multiple` | Multiple |
| `outside_head` | Outside <head> |

## Meta Keywords

`meta_keywords` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `missing` | Missing |
| `duplicate` | Duplicate |
| `multiple` | Multiple |

## PageSpeed

`page_speed` — Internal HTML URLs with 2xx response

| filter | label |
|---|---|
| `all` | All |

## Pagination

`pagination` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `containspagination` | Contains Pagination |
| `firstpage` | First Page |
| `paginatedgreaterthan2pages` | Paginated 2+ Pages |
| `notinanchortag` | Pagination URL Not in Anchor Tag |
| `non200urls` | Non-200 Pagination URLs |
| `unlinkedurls` | Unlinked Pagination URLs |
| `nonindexable` | Non-Indexable |
| `multiplepaginationurls` | Multiple Pagination URLs |
| `paginationloop` | Pagination Loop |
| `sequenceerror` | Sequence Error |

## Response Codes

`responsecode` — All Internal & External Crawled URLs

| filter | label |
|---|---|
| `all` | All |
| `blocked` | Blocked by Robots.txt |
| `blockedresource` | Blocked Resource |
| `noresponse` | No Response |
| `success` | Success (2xx) |
| `redirection` | Redirection (3xx) |
| `redirectionjavascript` | Redirection (JavaScript) |
| `redirectionmetarefresh` | Redirection (Meta Refresh) |
| `redirectionhttprefresh` | Redirection (HTTP Refresh) |
| `clienterror` | Client Error (4xx) |
| `servererror` | Server Error (5xx) |
| `error` | All Error (4xx 5xx & No Response) |
| `all.internal` | Internal All |
| `blocked.internal` | Internal Blocked by Robots.txt |
| `blockedresource.internal` | Internal Blocked Resource |
| `noresponse.internal` | Internal No Response |
| `success.internal` | Internal Success (2xx) |
| `redirection.internal` | Internal Redirection (3xx) |
| `redirectionjavascript.internal` | Internal Redirection (JavaScript) |
| `redirectionmetarefresh.internal` | Internal Redirection (Meta Refresh) |
| `redirectionhttprefresh.internal` | Internal Redirection (HTTP Refresh) |
| `redirect_chain.internal` | Internal Redirect Chain |
| `redirect_loop.internal` | Internal Redirect Loop |
| `clienterror.internal` | Internal Client Error (4xx) |
| `servererror.internal` | Internal Server Error (5xx) |
| `error.internal` | Internal All Error (4xx 5xx & No Response) |
| `all.external` | External All |
| `blocked.external` | External Blocked by Robots.txt |
| `blockedresource.external` | External Blocked Resource |
| `noresponse.external` | External No Response |
| `success.external` | External Success (2xx) |
| `redirection.external` | External Redirection (3xx) |
| `redirectionjavascript.external` | External Redirection (JavaScript) |
| `redirectionmetarefresh.external` | External Redirection (Meta Refresh) |
| `redirectionhttprefresh.external` | External Redirection (HTTP Refresh) |
| `clienterror.external` | External Client Error (4xx) |
| `servererror.external` | External Server Error (5xx) |
| `error.external` | External All Error (4xx 5xx & No Response) |

## Security

`security` — All internal and non-HTML external URLs

| filter | label |
|---|---|
| `all` | All |
| `http` | HTTP URLs |
| `https` | HTTPS URLs |
| `mixedcontent` | Mixed Content |
| `formurlinsecure` | Form URL Insecure |
| `httppageform` | Form on HTTP URL |
| `unsafecrossorigin` | Unsafe Cross-Origin Links |
| `missinghstsheader` | Missing HSTS Header |
| `badmimetype` | Bad Content Type |
| `missingcontenttypeoptionsheader` | Missing X-Content-Type-Options Header |
| `missingframeoptionsheader` | Missing X-Frame-Options Header |
| `protocolrelativelinks` | Protocol-Relative Resource Links |
| `missingcspheader` | Missing Content-Security-Policy Header |
| `missingreferrerpolicyheader` | Missing Secure Referrer-Policy Header |

## Sitemaps

`sitemaps` — Internal HTML/XML pages

| filter | label |
|---|---|
| `all` | All |
| `urls_in_sitemap` | URLs in Sitemap |
| `not_in_sitemap` | URLs not in Sitemap |
| `orphan_url` | Orphan URLs |
| `non_indexable_url_in_sitemap` | Non-Indexable URLs in Sitemap |
| `in_multiple_sitemaps` | URLs in Multiple Sitemaps |
| `over_50k_urls` | XML Sitemap with over 50k URLs |
| `over_50MB` | XML Sitemap over 50MB |

## Structured Data

`structured_data` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `contains_structured_data` | Contains Structured Data |
| `missing_structured_data` | Missing |
| `validation_errors` | Validation Errors |
| `validation_warnings` | Validation Warnings |
| `google_validation_errors` | Rich Result Validation Errors |
| `google_validation_warnings` | Rich Result Validation Warnings |
| `parse_errors` | Parse Errors |
| `microdata_urls` | Microdata URLs |
| `jsonld_urls` | JSON-LD URLs |
| `rdfa_urls` | RDFa URLs |
| `google_feature_detected` | Rich Result Feature Detected |

## Page Titles

`page_titles` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `missing` | Missing |
| `duplicate` | Duplicate |
| `over_x_characters` | Over {0} Characters |
| `below_x_characters` | Below {0} Characters |
| `over_x_pixels` | Over {0} Pixels |
| `below_x_pixels` | Below {0} Pixels |
| `same_as_h1` | Same as H1 |
| `multiple` | Multiple |
| `outside_head` | Outside <head> |

## URL

`url` — Internal URLs

| filter | label |
|---|---|
| `all` | All |
| `non_ascii_characters` | Non ASCII Characters |
| `underscores` | Underscores |
| `uppercase` | Uppercase |
| `parameters` | Parameters |
| `over_x_characters` | Over {0} Characters |
| `multiple_slashes` | Multiple Slashes |
| `repetitive_path` | Repetitive Path |
| `contains_space` | Contains Space |
| `internal_search` | Internal Search |
| `ga_tracking_parameters` | GA Tracking Parameters |
| `brokenbookmark` | Broken Bookmark |

## Change Detection

`parity` — Internal HTML pages that have changed between the previous and current crawl

| filter | label |
|---|---|
| `all` | All |
| `word_count` | Word Count |
| `crawl_depth` | Crawl Depth |
| `indexability` | Indexability |
| `page_titles` | Page Titles |
| `h1` | H1 |
| `meta_description` | Meta Description |
| `inlinks` | Inlinks |
| `unique_inlinks` | Unique Inlinks |
| `internal_outlinks` | Internal Outlinks |
| `unique_internal_outlinks` | Unique Internal Outlinks |
| `external_outlinks` | External Outlinks |
| `unique_external_outlinks` | Unique External Outlinks |
| `structure_data_unique_types` | Structured Data Unique Types |
| `content_change` | Content |

## Links

`links` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `no_internal_outlinks` | Pages Without Internal Outlinks |
| `internal_nofollow_outlinks` | Internal Nofollow Outlinks |
| `no_anchor_text_outlinks` | Internal Outlinks With No Anchor Text |
| `non_descriptive_anchor_text_outlinks` | Non-Descriptive Anchor Text In Internal Outlinks |
| `pages_with_high_external_outlinks` | Pages With High External Outlinks |
| `pages_with_high_internal_outlinks` | Pages With High Internal Outlinks |
| `follow.nofollow.inlinks` | Follow & Nofollow Internal Inlinks To Page |
| `internal.nofollow.inlinks.only` | Internal Nofollow Inlinks Only |
| `high_crawl_depth` | Pages With High Crawl Depth |
| `localhost_outlinks` | Outlinks To Localhost |
| `non_indexable_inlinks_only` | Non-Indexable Page Inlinks Only |
| `contains_uncrawlable` | Pages With Uncrawlable Internal Outlinks |
| `empty_href_outlinks` | Pages With Empty Anchor Tags |

## Validation

`validation` — Internal URLs with 2xx response

## Mobile

`mobile` — 

## AI

`ai` — Internal HTML URLs with 2xx response

## Accessibility

`accessibility` — 

| filter | label |
|---|---|
| `aria_input_field_name` | ARIA Input Fields Require Accessible Name |
| `landmark_banner_is_top_level` | Banner Landmark Must Not Be In Another Landmark |
| `server_side_image_map` | Server-Side Image Maps Must Not Be Used |
| `empty_heading` | Headings Should Not Be Empty |
| `aria_required_parent` | ARIA Roles Must Be Contained By Required Parent |
| `landmark_no_duplicate_contentinfo` | Page Must Not Have Multiple Contentinfo Landmarks |
| `input_image_alt` | Image Button Requires Alternate Text |
| `aria_conditional_attr` | ARIA Attribute Must Be Used As Specified For Role |
| `meta_viewport` | Meta Viewport Zoom & Scaling Disabled |
| `aria_dialog_name` | ARIA Dialog & Alertdialog Require Accessible Name |
| `frame_title` | Frames Require Title Attribute |
| `landmark_main_is_top_level` | Main Landmark Must Not Be In Another Landmark |
| `aria_text` | Role=text Should Have No Focusable Descendants |
| `link_in_text_block` | Links Must Be Distinguishable |
| `aria_braille_equivalent` | Aria-braille Require Non-braille Equivalent |
| `meta_refresh` | Timed Meta Refresh Must Not Exist |
| `marquee` | Deprecated <marquee> Element Must Not Be Used |
| `table_duplicate_name` | Table With Identical Summary & Caption Text |
| `aria_hidden_body` | Aria-hidden=true Must Not Be Used In <body> |
| `html_lang_valid` | HTML Element Lang Attribute Value Must Be Valid |
| `aria_progressbar_name` | ARIA Progressbar Nodes Require Accessible Name |
| `bypass` | Page Requires Means To Bypass Repeated Blocks |
| `page_has_heading_one` | Page Must Contain <h1> |
| `link_name` | Links Require Discernible Text |
| `aria_valid_attr_value` | ARIA Attributes Require Valid Values |
| `landmark_contentinfo_is_top_level` | Contentinfo Landmark Must Be Top Level Landmark |
| `aria_roles` | ARIA Roles Require Valid Values |
| `frame_focusable_content` | Frames With Focusable Content Must Not Use tabindex=-1 |
| `landmark_no_duplicate_banner` | Page Must Not Have More Than One Banner Landmark |
| `identical_links_same_purpose` | Links With Same Accessible Name |
| `avoid_inline_spacing` | Inline Text Spacing Must Be Adjustable |
| `presentation_role_conflict` | Ensure Elements Marked Presentational Are Ignored |
| `html_xml_lang_mismatch` | HTML Lang & XML Lang Value Should Match |
| `target_size` | Touch Targets Require Sufficient Size & Spacing |
| `nested_interactive` | Interactive Controls Must Not Be Nested |
| `heading_order` | Heading Levels Should Only Increase By One |
| `button_name` | Buttons Require Discernible Text |
| `aria_allowed_attr` | Elements Must Use Allowed ARIA Attributes |
| `form_field_multiple_labels` | Form Field Must Not Have Multiple Label Elements |
| `svg_img_alt` | SVG Images & Graphics Require Accessible Text |
| `input_button_name` | Input Buttons Require Discernible Text |
| `color_contrast` | Text Requires Higher Color Contrast to Background |
| `aria_meter_name` | ARIA Meter Nodes Require Accessible Name |
| `frame_title_unique` | Frames Require Unique Title Attribute |
| `summary_name` | Summary Elements Require Discernible Text |
| `document_title` | Page Must Contain <title> |
| `aria_hidden_focus` | Aria-hidden Elements Contains Focusable Elements |
| `color_contrast_enhanced` | Text Requires Higher Color Contrast Ratio |
| `tabindex` | Elements Must Not Have Tabindex Greater Than Zero |
| `aria_treeitem_name` | ARIA Treeitem Nodes Require Accessible Name |
| `skip_link` | Skip-link Target Should Exist & Be Focusable |
| `scope_attr_valid` | Scope Attribute Should Be Used Correctly On Tables |
| `valid_lang` | Lang Attribute Requires Valid Value |
| `aria_valid_attr` | ARIA Attributes Require Valid Names |
| `aria_tooltip_name` | ARIA Tooltip Nodes Require Accessible Name |
| `aria_deprecated_role` | Deprecated ARIA Roles Must Not Be Used |
| `listitem` | List Items Must Be Contained In List Elements |
| `landmark_no_duplicate_main` | Page Requires At Most One Main Landmark |
| `image_redundant_alt` | Alt Text Should Not Be Repeated As Text |
| `list` | Lists Must Only Contain <li> Content Elements |
| `html_has_lang` | HTML Element Requires Lang Attribute |
| `role_img_alt` | Elements Marked role=img Require Alternate Text |
| `object_alt` | <object> Elements Require Alternate Text |
| `video_caption` | <video> Elements Require <track> For Captions |
| `image_alt` | Images Require Alternate Text |
| `aria_required_attr` | Required ARIA Attributes Must Be Provided |
| `accesskeys` | Accesskey Attribute Value Must Be Unique |
| `aria_required_children` | Certain ARIA Roles Must Contain Specific Children |
| `area_alt` | Active <area> Elements Require Alternate Text |
| `th_has_data_cells` | <th> Element Requires Associated Data Cells |
| `aria_command_name` | ARIA Commands Require Accessible Name |
| `td_headers_attr` | Table Header Attr Must Refer To Cell In Same Table |
| `definition_list` | <dl> Must Only Have Ordered <dt> & <dd> Groups |
| `frame_tested` | Frames Should Be Tested With axe-core |
| `aria_prohibited_attr` | Elements Must Only Use Permitted ARIA Attributes |
| `select_name` | Select Element Requires Accessible Name |
| `scrollable_region_focusable` | Scrollable Region Requires Keyboard Access |
| `meta_viewport_large` | Meta Viewport Should Allow Zoom & Scale Up to 500% |
| `duplicate_id_aria` | IDs Used In ARIA & Labels Must Be Unique |
| `autocomplete_valid` | Autocomplete Attribute Must Be Used Correctly |
| `label` | Form <input> Elements Require Labels |
| `region` | All Page Content Must Be Contained By Landmarks |
| `blink` | <blink> Elements Deprecated & Must Not Be Used |
| `empty_table_header` | Table Headers Require Discernible Text |
| `landmark_unique` | Landmarks Require Unique Role Or Accessible Name |
| `aria_allowed_role` | ARIA Role Should Be Appropriate For Element |
| `dlitem` | <dt> & <dd> Elements Must Be Contained by <dl> |
| `landmark_one_main` | Page Requires One Main Landmark |
| `no_autoplay_audio` | <video> or <audio> Elements Must Not Auto-play |
| `label_title_only` | Form Elements Should Have Visible Label |
| `landmark_complementary_is_top_level` | Complementary Landmarks & Asides Must Be Top Level |
| `meta_refresh_no_exceptions` | Delayed Meta Refresh Must Not Be Used |
| `aria_toggle_field_name` | ARIA Toggle Fields Require Accessible Name |
| `aria_tab_name` | ARIA Tab Nodes Must Have An Accessible Name |
| `label_content_name_mismatch` | Elements Must Have Their Visible Text As Part Of Their Accessible Name |
| `score_poor` | Accessibility Score Poor |
| `score_needs_improvement` | Accessibility Score Needs Improvement |
| `score_good` | Accessibility Score Good |

## Social

`social` — Internal HTML pages with 2xx response

| filter | label |
|---|---|
| `all` | All |
| `og_missing` | Missing OG Tags |
| `og_incomplete` | Incomplete OG Tags |
| `og_duplicate_title` | Duplicate OG Title |
| `og_duplicate_description` | Duplicate OG Description |
| `og_multiple` | Multiple OG Tags |
| `og_non_canonical_url` | Non-Canonical OG URL |
| `og_image_non_200` | Non-200 OG Image URL |
| `og_image_invalid` | Invalid OG Image |
| `og_image_relative` | Relative OG Image URL |
| `og_image_over_5mb` | OG Image Over 5MB |
| `og_image_incorrect_size` | OG Image Incorrect Size or Ratio |
| `og_outside_head` | OG Tags Outside <head> |
| `x_missing` | Missing X Cards |
| `x_incomplete` | Incomplete X Cards |
| `x_duplicate_title` | Duplicate X Card Title |
| `x_duplicate_description` | Duplicate X Card Description |
| `x_multiple` | Multiple X Cards |
| `x_using_property` | X Cards Using Property |
| `x_image_non_200` | Non-200 X Card Image URL |
| `x_image_invalid` | Invalid X Card Image |
| `x_image_relative` | Relative X Card Image URL |
| `x_image_over_5mb` | X Card Image Over 5MB |
| `x_image_incorrect_size` | X Card Image Incorrect Size or Ratio |
| `x_outside_head` | X Cards Outside <head> |

## Dashboard

`dashboard` — 

