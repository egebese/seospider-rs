# Issues

All 351 issue filter keys the engine can report, with tab, severity and priority.

Source of truth: `spec/issue_registry.json` (extracted from the jar). Coverage is
enforced by `crates/sfcore/tests/spec_coverage.rs`.

| filterKey | tab | severity | priority | label |
|---|---|---|---|---|
| `RESPONSE_CODE_INTERNAL_BLOCKED` | responsecode | WARNING | HIGH | Internal Blocked by Robots.txt |
| `RESPONSE_CODE_INTERNAL_BLOCKED_RESOURCE` | responsecode | WARNING | HIGH | Internal Blocked Resource |
| `RESPONSE_CODE_INTERNAL_NO_RESPONSE` | responsecode | ISSUE | HIGH | Internal No Response |
| `RESPONSE_CODE_INTERNAL_REDIRECTION` | responsecode | WARNING | LOW | Internal Redirection (3xx) |
| `RESPONSE_CODE_INTERNAL_REDIRECTION_JS` | responsecode | WARNING | LOW | Internal Redirection (JavaScript) |
| `RESPONSE_CODE_INTERNAL_REDIRECTION_META_REFRESH` | responsecode | WARNING | LOW | Internal Redirection (Meta Refresh) |
| `RESPONSE_CODE_INTERNAL_REDIRECTION_HTTP_REFRESH` | responsecode | WARNING | LOW | Internal Redirection (HTTP Refresh) |
| `RESPONSE_CODE_INTERNAL_REDIRECT_CHAIN` | responsecode | WARNING | MEDIUM | Internal Redirect Chain |
| `RESPONSE_CODE_INTERNAL_REDIRECT_LOOP` | responsecode | ISSUE | HIGH | Internal Redirect Loop |
| `RESPONSE_CODE_INTERNAL_CLIENT_ERROR` | responsecode | ISSUE | HIGH | Internal Client Error (4xx) |
| `RESPONSE_CODE_INTERNAL_SERVER_ERROR` | responsecode | ISSUE | HIGH | Internal Server Error (5xx) |
| `RESPONSE_CODE_EXTERNAL_BLOCKED_RESOURCE` | responsecode | WARNING | MEDIUM | External Blocked Resource |
| `RESPONSE_CODE_EXTERNAL_NO_RESPONSE` | responsecode | WARNING | LOW | External No Response |
| `RESPONSE_CODE_EXTERNAL_CLIENT_ERROR` | responsecode | WARNING | LOW | External Client Error (4xx) |
| `RESPONSE_CODE_EXTERNAL_SERVER_ERROR` | responsecode | WARNING | LOW | External Server Error (5xx) |
| `URL_NON_ASCII_CHARACTERS` | url | WARNING | LOW | Non ASCII Characters |
| `URL_UNDERSCORES` | url | OPPORTUNITY | LOW | Underscores |
| `URL_UPPERCASE` | url | WARNING | LOW | Uppercase |
| `URL_PARAMETERS` | url | WARNING | LOW | Parameters |
| `URL_OVER_X_CHARACTERS` | url | OPPORTUNITY | LOW | Over {0} Characters |
| `URL_MULTIPLE_SLASHES` | url | ISSUE | LOW | Multiple Slashes |
| `URL_REPETITIVE_PATH` | url | WARNING | LOW | Repetitive Path |
| `URL_CONTAINS_SPACE` | url | ISSUE | LOW | Contains Space |
| `URL_BROKEN_BOOKMARK` | url | ISSUE | LOW | Broken Bookmark |
| `URL_INTERNAL_SEARCH_URL` | url | WARNING | LOW | Internal Search |
| `URL_GA_TRACKING_PARAMETERS` | url | WARNING | LOW | GA Tracking Parameters |
| `TITLE_MISSING` | page_titles | ISSUE | HIGH | Missing |
| `TITLE_DUPLICATE` | page_titles | OPPORTUNITY | MEDIUM | Duplicate |
| `TITLE_OVER_X_CHARACTERS` | page_titles | OPPORTUNITY | MEDIUM | Over {0} Characters |
| `TITLE_BELOW_X_CHARACTERS` | page_titles | OPPORTUNITY | MEDIUM | Below {0} Characters |
| `TITLE_OVER_X_PIXELS` | page_titles | OPPORTUNITY | MEDIUM | Over {0} Pixels |
| `TITLE_BELOW_X_PIXELS` | page_titles | OPPORTUNITY | MEDIUM | Below {0} Pixels |
| `TITLE_SAME_AS_H1` | page_titles | OPPORTUNITY | LOW | Same as H1 |
| `TITLE_MULTIPLE` | page_titles | ISSUE | HIGH | Multiple |
| `TITLE_OUTSIDE_HEAD` | page_titles | ISSUE | HIGH | Outside <head> |
| `META_DESCRIPTON_MISSING` | meta_description | OPPORTUNITY | LOW | Missing |
| `META_DESCRIPTON_DUPLICATE` | meta_description | OPPORTUNITY | LOW | Duplicate |
| `META_DESCRIPTON_OVER_X_CHARACTERS` | meta_description | OPPORTUNITY | LOW | Over {0} Characters |
| `META_DESCRIPTON_BELOW_X_CHARACTERS` | meta_description | OPPORTUNITY | LOW | Below {0} Characters |
| `META_DESCRIPTON_OVER_X_PIXELS` | meta_description | OPPORTUNITY | LOW | Over {0} Pixels |
| `META_DESCRIPTON_BELOW_X_PIXELS` | meta_description | OPPORTUNITY | LOW | Below {0} Pixels |
| `META_DESCRIPTON_MULTIPLE` | meta_description | ISSUE | MEDIUM | Multiple |
| `META_DESCRIPTION_OUTSIDE_HEAD` | meta_description | ISSUE | MEDIUM | Outside <head> |
| `H1_MISSING` | h1 | ISSUE | MEDIUM | Missing |
| `H1_DUPLICATE` | h1 | OPPORTUNITY | LOW | Duplicate |
| `H1_OVER_X_CHARACTERS` | h1 | OPPORTUNITY | LOW | Over {0} Characters |
| `H1_MULTIPLE` | h1 | WARNING | MEDIUM | Multiple |
| `H1_ALT_TEXT_IN_H1` | h1 | WARNING | LOW | Alt Text in H1 |
| `H1_NON_SEQUENTIAL` | h1 | WARNING | LOW | Non-Sequential |
| `H2_MISSING` | h2 | WARNING | LOW | Missing |
| `H2_DUPLICATE` | h2 | OPPORTUNITY | LOW | Duplicate |
| `H2_OVER_X_CHARACTERS` | h2 | OPPORTUNITY | LOW | Over {0} Characters |
| `H2_MULTIPLE` | h2 | WARNING | LOW | Multiple |
| `H2_NON_SEQUENTIAL` | h2 | WARNING | LOW | Non-Sequential |
| `IMAGES_OVER_X_KB` | images | OPPORTUNITY | MEDIUM | Over {0} kB |
| `IMAGES_MISSING_ALT_TEXT` | images | ISSUE | LOW | Missing Alt Text |
| `IMAGES_MISSING_ALT_ATTRIBUTE` | images | ISSUE | LOW | Missing Alt Attribute |
| `IMAGES_ALT_TEXT_OVER_X_CHARACTERS` | images | OPPORTUNITY | LOW | Alt Text Over {0} Characters |
| `IMAGES_BACKGROUND_IMAGES` | images | WARNING | LOW | Background Images |
| `IMAGES_INCORRECTLY_SIZED_IMAGES` | images | OPPORTUNITY | LOW | Incorrectly Sized Images |
| `IMAGES_MISSING_SIZE_ATTRIBUTES` | images | OPPORTUNITY | LOW | Missing Size Attributes |
| `IMAGES_MISSING_IMAGE_TITLE` | images | OPPORTUNITY | LOW | Missing Image Title |
| `CANONICALS_CANONICALISED` | canonicals | WARNING | HIGH | Canonicalised |
| `CANONICALS_MISSING` | canonicals | WARNING | MEDIUM | Missing |
| `CANONICALS_MULTIPLE` | canonicals | WARNING | LOW | Multiple |
| `CANONICALS_NON_INDEXABLE_CANONICAL` | canonicals | ISSUE | HIGH | Non-Indexable Canonical |
| `CANONICALS_MULTIPLE_CONFLICTING` | canonicals | ISSUE | HIGH | Multiple Conflicting |
| `CANONICALS_CANONICAL_IS_RELATIVE` | canonicals | WARNING | LOW | Canonical Is Relative |
| `CANONICALS_UNLINKED` | canonicals | WARNING | MEDIUM | Unlinked |
| `CANONICALS_INVALID_ATTRIBUTES` | canonicals | ISSUE | HIGH | Invalid Attribute In Annotation |
| `CANONICALS_CONTAINS_FRAGMENT_URL` | canonicals | ISSUE | HIGH | Contains Fragment URL |
| `CANONICALS_OUTSIDE_HEAD` | canonicals | ISSUE | HIGH | Outside <head> |
| `PAGINATION_PAGINATION_NOT_IN_ANCHOR` | pagination | ISSUE | HIGH | Pagination URL Not in Anchor Tag |
| `PAGINATION_NON_200_PAGINATION_URLS` | pagination | ISSUE | HIGH | Non-200 Pagination URLs |
| `PAGINATION_UNLINKED_PAGINATION_URLS` | pagination | ISSUE | MEDIUM | Unlinked Pagination URLs |
| `PAGINATION_NON_INDEXABLE` | pagination | WARNING | HIGH | Non-Indexable |
| `PAGINATION_MULTIPLE_PAGINATION_URLS` | pagination | ISSUE | LOW | Multiple Pagination URLs |
| `PAGINATION_PAGINATION_LOOP` | pagination | ISSUE | LOW | Pagination Loop |
| `PAGINATION_SEQUENCE_ERROR` | pagination | ISSUE | LOW | Sequence Error |
| `DIRECTIVES_NOINDEX` | directives | WARNING | HIGH | Noindex |
| `DIRECTIVES_NOFOLLOW` | directives | WARNING | HIGH | Nofollow |
| `DIRECTIVES_NONE` | directives | WARNING | HIGH | None |
| `DIRECTIVES_NOSNIPPET` | directives | WARNING | LOW | NoSnippet |
| `DIRECTIVES_NOODP` | directives | WARNING | LOW | NoODP |
| `DIRECTIVES_NOYDIR` | directives | WARNING | LOW | NoYDIR |
| `DIRECTIVES_NOIMAGEINDEX` | directives | WARNING | LOW | NoImageIndex |
| `DIRECTIVES_NOTRANSLATE` | directives | WARNING | LOW | NoTranslate |
| `DIRECTIVES_UNAVAILABLE_AFTER` | directives | WARNING | MEDIUM | Unavailable_After |
| `DIRECTIVES_OUTSIDE_HEAD` | directives | ISSUE | HIGH | Outside <head> |
| `HREFLANG_NON_200_HREFLANG_URLS` | hreflang | ISSUE | HIGH | Non-200 hreflang URLs |
| `HREFLANG_UNLINKED_HREFLANG_URLS` | hreflang | ISSUE | MEDIUM | Unlinked hreflang URLs |
| `HREFLANG_MISSING_RETURN_LINKS` | hreflang | ISSUE | HIGH | Missing Return Links |
| `HREFLANG_INCONSISTENT_LANGUAGE_RETURN_LINKS` | hreflang | ISSUE | HIGH | Inconsistent Language & Region Return Links |
| `HREFLANG_NON_CANONICAL_RETURN_LINKS` | hreflang | ISSUE | HIGH | Non-Canonical Return Links |
| `HREFLANG_NO_INDEX_RETURN_LINKS` | hreflang | ISSUE | HIGH | Noindex Return Links |
| `HREFLANG_INCORRECT_LANGUAGE_CODES` | hreflang | ISSUE | HIGH | Incorrect Language & Region Codes |
| `HREFLANG_MULTIPLE_ENTRIES` | hreflang | ISSUE | HIGH | Multiple Entries |
| `HREFLANG_MISSING_SELF_REFERENCE` | hreflang | WARNING | LOW | Missing Self Reference |
| `HREFLANG_SELF_REFERENCE_ONLY` | hreflang | ISSUE | HIGH | Self Reference Only |
| `HREFLANG_HTML_LANG_MISMATCH` | hreflang | WARNING | MEDIUM | Mismatch with HTML Lang Attribute |
| `HREFLANG_NOT_USING_CANONICAL` | hreflang | ISSUE | HIGH | Not Using Canonical |
| `HREFLANG_MISSING_XDEFAULT` | hreflang | WARNING | LOW | Missing X-Default |
| `HREFLANG_OUTSIDE_HEAD` | hreflang | ISSUE | HIGH | Outside <head> |
| `JAVASCRIPT_OLD_AJAX_CRAWLING_SCHEME` | javascript | ISSUE | MEDIUM | Uses Old AJAX Crawling Scheme URLs |
| `JAVASCRIPT_OLD_AJAX_CRAWLING_META_FRAGMENT_TAG` | javascript | ISSUE | MEDIUM | Uses Old AJAX Crawling Scheme Meta Fragment Tag |
| `JAVASCRIPT_TITLE_JS_ONLY` | javascript | WARNING | MEDIUM | Page Title Only in Rendered HTML |
| `JAVASCRIPT_TITLE_JS_UPDATED` | javascript | WARNING | MEDIUM | Page Title Updated by JavaScript |
| `JAVASCRIPT_H1_JS_ONLY` | javascript | WARNING | MEDIUM | H1 Only in Rendered HTML |
| `JAVASCRIPT_H1_JS_UPDATED` | javascript | WARNING | MEDIUM | H1 Updated by JavaScript |
| `JAVASCRIPT_METADESCRIPTION_JS_ONLY` | javascript | WARNING | MEDIUM | Meta Description Only in Rendered HTML |
| `JAVASCRIPT_METADESCRIPTION_JS_UPDATED` | javascript | WARNING | MEDIUM | Meta Description Updated by JavaScript |
| `JAVASCRIPT_CANONICAL_JS_ONLY` | javascript | WARNING | LOW | Canonical Only in Rendered HTML |
| `JAVASCRIPT_CANONICAL_MISMATCH` | javascript | ISSUE | HIGH | Canonical Mismatch |
| `JAVASCRIPT_NO_INDEX_ONLY_IN_HTML` | javascript | ISSUE | MEDIUM | Noindex Only in Original HTML |
| `JAVASCRIPT_NO_FOLLOW_ONLY_IN_HTML` | javascript | ISSUE | HIGH | Nofollow Only in Original HTML |
| `JAVASCRIPT_CONTAINS_JS_LINKS` | javascript | WARNING | MEDIUM | Contains JavaScript Links |
| `JAVASCRIPT_CONTAINS_JS_CONTENT` | javascript | WARNING | MEDIUM | Contains JavaScript Content |
| `JAVASCRIPT_PAGES_WITH_BLOCKED_RESOURCES` | javascript | WARNING | HIGH | Pages with Blocked Resources |
| `JAVASCRIPT_PAGES_WITH_JS_ERRORS` | javascript | WARNING | LOW | Pages with JavaScript Errors |
| `AMP_NON_200` | amp | ISSUE | HIGH | Non-200 Response |
| `MISSING_NON_AMP_RETURN_LINK` | amp | ISSUE | HIGH | Missing Non-AMP Return Link |
| `AMP_MISSING_CANONICAL_TO_NON_AMP` | amp | ISSUE | HIGH | Missing Canonical to Non-AMP |
| `AMP_NON_INDEXABLE_CANONICAL` | amp | ISSUE | HIGH | Non-Indexable Canonical |
| `AMP_INDEXABLE` | amp | WARNING | HIGH | Indexable |
| `AMP_MISSING_AMP_TAG` | amp | ISSUE | HIGH | Missing <html amp> Tag |
| `AMP_MISSING_DOCTYPE` | amp | ISSUE | HIGH | Missing/Invalid <!doctype html> Tag |
| `AMP_MISSING_HEAD` | amp | ISSUE | HIGH | Missing <head> Tag |
| `AMP_MISSING_BODY` | amp | ISSUE | HIGH | Missing <body> Tag |
| `AMP_MISSING_CANONICAL` | amp | ISSUE | HIGH | Missing Canonical |
| `AMP_MISSING_CHARSET` | amp | ISSUE | HIGH | Missing/Invalid <meta charset> Tag |
| `AMP_MISSING_VIEWPORT` | amp | ISSUE | HIGH | Missing/Invalid <meta viewport> Tag |
| `AMP_MISSING_AMP_SCRIPT` | amp | ISSUE | HIGH | Missing/Invalid AMP Script |
| `AMP_MISSING_AMP_BOILERPLATE` | amp | ISSUE | HIGH | Missing/Invalid AMP Boilerplate |
| `AMP_CONTAINS_DISALLOWED_HTML` | amp | ISSUE | HIGH | Contains Disallowed HTML |
| `AMP_OTHER_VALIDATION_ERRORS` | amp | ISSUE | HIGH | Other Validation Errors |
| `STRUCTURED_DATA_MISSING_STRUCTURED_DATA` | structured_data | OPPORTUNITY | LOW | Missing |
| `STRUCTURED_DATA_VALIDATION_ERRORS` | structured_data | ISSUE | HIGH | Validation Errors |
| `STRUCTURED_DATA_VALIDATION_WARNINGS` | structured_data | ISSUE | HIGH | Validation Warnings |
| `STRUCTURED_DATA_GOOGLE_VALIDATION_ERRORS` | structured_data | ISSUE | HIGH | Rich Result Validation Errors |
| `STRUCTURED_DATA_GOOGLE_VALIDATION_WARNINGS` | structured_data | OPPORTUNITY | LOW | Rich Result Validation Warnings |
| `STRUCTURED_DATA_PARSE_ERRORS` | structured_data | ISSUE | HIGH | Parse Errors |
| `SITEMAPS_NOT_IN_SITEMAP` | sitemaps | ISSUE | MEDIUM | URLs not in Sitemap |
| `SITEMAPS_ORPHAN_URL` | sitemaps | ISSUE | MEDIUM | Orphan URLs |
| `SITEMAPS_NON_INDEXABLE_URL_IN_SITEMAP` | sitemaps | ISSUE | MEDIUM | Non-Indexable URLs in Sitemap |
| `SITEMAPS_IN_MULTIPLE_SITEMAPS` | sitemaps | WARNING | LOW | URLs in Multiple Sitemaps |
| `SITEMAPS_OVER_50K_URLS` | sitemaps | ISSUE | HIGH | XML Sitemap with over 50k URLs |
| `SITEMAPS_OVER_50_MB` | sitemaps | ISSUE | HIGH | XML Sitemap over 50MB |
| `GA_HIGH_BOUNCE_RATE` | analytics | WARNING | LOW | Bounce Rate Above {0}% |
| `GA_NO_GA_DATA` | analytics | WARNING | LOW | No GA Data |
| `GA_NON_INDEXABLE_WITH_GA_DATA` | analytics | WARNING | LOW | Non-Indexable with GA Data |
| `GA_ORPHAN_URLS` | analytics | ISSUE | MEDIUM | Orphan URLs |
| `GSC_NO_DATA` | search_console | WARNING | LOW | No Search Analytics Data |
| `GSC_NON_INDEXABLE_WITH_GSC_DATA` | search_console | WARNING | LOW | Non-Indexable with Search Analytics Data |
| `GSC_ORPHAN_URLS` | search_console | ISSUE | MEDIUM | Orphan URLs |
| `GSC_URL_NOT_ON_GOOGLE` | search_console | WARNING | LOW | URL is Not on Google |
| `GSC_INDEXABLE_URL_NOT_INDEXED` | search_console | WARNING | HIGH | Indexable URL Not Indexed |
| `GSC_URL_ON_GOOGLE_WITH_ISSUES` | search_console | ISSUE | MEDIUM | URL is on Google But Has Issues |
| `GSC_USER_CANONICAL_NOT_SELECTED` | search_console | WARNING | MEDIUM | User-Declared Canonical Not Selected |
| `GSC_PAGE_NOT_MOBILE_FRIENDLY` | search_console | ISSUE | HIGH | Page is Not Mobile Friendly |
| `GSC_AMP_URL_INVALID` | search_console | ISSUE | MEDIUM | AMP URL Invalid |
| `GSC_RICH_RESULT_INVALID` | search_console | ISSUE | MEDIUM | Rich Result Invalid |
| `PAGESPEED_UNMINIFIED_CSS` | page_speed | OPPORTUNITY | MEDIUM | Minify CSS |
| `PAGESPEED_UNMINIFIED_JAVASCRIPT` | page_speed | OPPORTUNITY | MEDIUM | Minify JavaScript |
| `PAGESPEED_UNUSED_CSS_RULES` | page_speed | OPPORTUNITY | MEDIUM | Reduce Unused CSS |
| `PAGESPEED_UNUSED_JAVASCRIPT` | page_speed | OPPORTUNITY | MEDIUM | Reduce Unused JavaScript |
| `PAGESPEED_BOOTUP_TIME` | page_speed | OPPORTUNITY | MEDIUM | Reduce JavaScript Execution Time |
| `PAGESPEED_MAIN_THREAD_WORK_BREAKDOWN` | page_speed | OPPORTUNITY | MEDIUM | Minimize Main-Thread Work |
| `PAGESPEED_LAYOUT_SHIFT_CULPRITS` | page_speed | OPPORTUNITY | MEDIUM | Layout Shift Culprits |
| `PAGESPEED_DOCUMENT_LATENCY_INSIGHT` | page_speed | OPPORTUNITY | MEDIUM | Document Request Latency |
| `PAGESPEED_OPTIMIZE_DOM_SIZE` | page_speed | OPPORTUNITY | LOW | Optimize DOM Size |
| `PAGESPEED_FONT_DISPLAY` | page_speed | OPPORTUNITY | LOW | Font Display |
| `PAGESPEED_IMPROVE_IMAGE_DELIVERY` | page_speed | OPPORTUNITY | MEDIUM | Improve Image Delivery |
| `PAGESPEED_LEGACY_JAVASCRIPT` | page_speed | OPPORTUNITY | MEDIUM | Legacy JavaScript |
| `PAGESPEED_RENDER_BLOCKING_REQUESTS` | page_speed | OPPORTUNITY | MEDIUM | Render Blocking Requests |
| `PAGESPEED_USE_EFFICIENT_CACHE_LIFETIMES` | page_speed | OPPORTUNITY | MEDIUM | Use Efficient Cache Lifetimes |
| `PAGESPEED_LCP_REQUEST_DISCOVERY` | page_speed | OPPORTUNITY | MEDIUM | LCP Request Discovery |
| `PAGESPEED_FORCED_REFLOW` | page_speed | OPPORTUNITY | MEDIUM | Forced Reflow |
| `PAGESPEED_AVOID_ENORMOUS_NETWORK_PAYLOADS` | page_speed | OPPORTUNITY | MEDIUM | Avoid Enormous Network Payloads |
| `PAGESPEED_NETWORK_DEPENDENCY_TREE` | page_speed | OPPORTUNITY | MEDIUM | Network Dependency Tree |
| `PAGESPEED_DUPLICATED_JAVASCRIPT` | page_speed | OPPORTUNITY | MEDIUM | Duplicated JavaScript |
| `SECURITY_HTTP` | security | ISSUE | HIGH | HTTP URLs |
| `SECURITY_MIXED_CONTENT` | security | ISSUE | HIGH | Mixed Content |
| `SECURITY_FORM_URL_INSECURE` | security | ISSUE | HIGH | Form URL Insecure |
| `SECURITY_FORM_ON_HTTP_PAGE` | security | ISSUE | HIGH | Form on HTTP URL |
| `SECURITY_UNSAFE_CROSS_ORIGIN` | security | WARNING | LOW | Unsafe Cross-Origin Links |
| `SECURITY_MISSING_HSTS_HEADER` | security | WARNING | LOW | Missing HSTS Header |
| `SECURITY_BAD_MIME_TYPE` | security | WARNING | LOW | Bad Content Type |
| `SECURITY_MISSING_CONTENT_TYPE_HEADER` | security | WARNING | LOW | Missing X-Content-Type-Options Header |
| `SECURITY_MISSING_FRAME_HEADER` | security | WARNING | LOW | Missing X-Frame-Options Header |
| `SECURITY_PROTOCOL_RELATIVE_URLS` | security | WARNING | LOW | Protocol-Relative Resource Links |
| `SECURITY_MISSING_CSP_HEADER` | security | WARNING | LOW | Missing Content-Security-Policy Header |
| `SECURITY_MISSING_SECURE_REFERRER_POLICY` | security | WARNING | LOW | Missing Secure Referrer-Policy Header |
| `CONTENT_LANGUAGE_ERRORS_MISSPELT` | content | ISSUE | MEDIUM | Spelling Errors |
| `CONTENT_LANGUAGE_ERRORS_GRAMMAR` | content | ISSUE | MEDIUM | Grammar Errors |
| `CONTENT_NEAR_DUPLICATES` | content | WARNING | MEDIUM | Near Duplicates |
| `CONTENT_COSINE_SIMILARITY` | content | WARNING | MEDIUM | Semantically Similar |
| `CONTENT_LOW_RELEVANCE` | content | WARNING | LOW | Low Relevance Content |
| `CONTENT_DUPLICATES` | content | ISSUE | HIGH | Exact Duplicates |
| `CONTENT_LOW_CONTENT_PAGES` | content | OPPORTUNITY | MEDIUM | Low Content Pages |
| `CONTENT_READABILITY_DIFFICULT` | content | OPPORTUNITY | LOW | Readability Difficult |
| `CONTENT_READABILITY_VERY_DIFFICULT` | content | OPPORTUNITY | LOW | Readability Very Difficult |
| `CONTENT_LOREM_IPSUM_PLACEHOLDER` | content | WARNING | HIGH | Lorem Ipsum Placeholder |
| `CONTENT_SOFT_404_PAGES` | content | WARNING | HIGH | Soft 404 Pages |
| `LINKS_NO_INTERNAL_OUTLINKS` | links | WARNING | HIGH | Pages Without Internal Outlinks |
| `LINKS_NOFOLLOW_INTERNAL_OUTLINKS` | links | WARNING | LOW | Internal Nofollow Outlinks |
| `LINKS_NO_ANCHOR_TEXT_OUTLINKS` | links | OPPORTUNITY | LOW | Internal Outlinks With No Anchor Text |
| `LINKS_NON_DESCRIPTIVE_ANCHOR_TEXT_OUTLINKS` | links | OPPORTUNITY | LOW | Non-Descriptive Anchor Text In Internal Outlinks |
| `LINKS_HIGH_EXTERNAL_OUTLINKS` | links | WARNING | LOW | Pages With High External Outlinks |
| `LINKS_HIGH_INTERNAL_OUTLINKS` | links | WARNING | LOW | Pages With High Internal Outlinks |
| `LINKS_FOLLOW_NOFOLLOW_INLINKS` | links | WARNING | LOW | Follow & Nofollow Internal Inlinks To Page |
| `LINKS_INTERNAL_NOFOLLOW_INLINKS_ONLY` | links | WARNING | LOW | Internal Nofollow Inlinks Only |
| `LINKS_HIGH_CRAWL_DEPTH` | links | OPPORTUNITY | MEDIUM | Pages With High Crawl Depth |
| `LINKS_LOCAL_HOST_OUTLINKS` | links | ISSUE | HIGH | Outlinks To Localhost |
| `LINKS_NON_INDEXABLE_PAGE_INLINKS_ONLY` | links | WARNING | HIGH | Non-Indexable Page Inlinks Only |
| `LINKS_CONTAINS_UNCRAWLABLE` | links | WARNING | HIGH | Pages With Uncrawlable Internal Outlinks |
| `LINKS_EMPTY_HREF_OUTLINKS` | links | ISSUE | HIGH | Pages With Empty Anchor Tags |
| `VALIDATION_INVALID_ELEMENTS_IN_HEAD` | validation | WARNING | HIGH | Invalid HTML Elements in <head> |
| `VALIDATION_HEAD_NOT_FIRST_ELEMENT` | validation | WARNING | HIGH | <head> Not First In <html> Element |
| `VALIDATION_MISSING_HEAD` | validation | ISSUE | HIGH | Missing <head> Tag |
| `VALIDATION_MULTIPLE_HEADS` | validation | ISSUE | HIGH | Multiple <head> Tags |
| `VALIDATION_MISSING_BODY` | validation | ISSUE | HIGH | Missing <body> Tag |
| `VALIDATION_MULTIPLE_BODIES` | validation | ISSUE | HIGH | Multiple <body> Tags |
| `VALIDATION_DOCUMENT_OVER_X_MB` | validation | ISSUE | HIGH | HTML Document Over {0}MB |
| `VALIDATION_RESOURCE_OVER_X_MB` | validation | ISSUE | HIGH | Resource Over {0}MB |
| `VALIDATION_BODY_ELEMENT_PRECEDING_HTML` | validation | WARNING | HIGH | <body> Element Preceding <html> |
| `VALIDATION_HIGH_CARBON_RATING` | validation | OPPORTUNITY | LOW | High Carbon Rating |
| `MOBILE_VIEWPORT_NOT_SET` | mobile | ISSUE | HIGH | Viewport Not Set |
| `MOBILE_TARGET_SIZE` | mobile | ISSUE | MEDIUM | Target Size |
| `MOBILE_CONTENT_NOT_SIZED_CORRECTLY` | mobile | ISSUE | HIGH | Content Not Sized Correctly |
| `MOBILE_ILLEGIBLE_FONT_SIZE` | mobile | ISSUE | HIGH | Illegible Font Size |
| `MOBILE_UNSUPPORTED_PLUGINS` | mobile | ISSUE | HIGH | Contains Unsupported Plugins |
| `MOBILE_MOBILE_ALTERNATE_LINK` | mobile | WARNING | HIGH | Mobile Alternate Link |
| `ACCESSIBILITY_RULE_ACCESSKEYS` | accessibility | WARNING | HIGH | Accesskey Attribute Value Must Be Unique |
| `ACCESSIBILITY_RULE_PRESENTATION_ROLE_CONFLICT` | accessibility | WARNING | LOW | Ensure Elements Marked Presentational Are Ignored |
| `ACCESSIBILITY_RULE_TABINDEX` | accessibility | WARNING | HIGH | Elements Must Not Have Tabindex Greater Than Zero |
| `ACCESSIBILITY_RULE_SCROLLABLE_REGION_FOCUSABLE` | accessibility | WARNING | HIGH | Scrollable Region Requires Keyboard Access |
| `ACCESSIBILITY_RULE_SKIP_LINK` | accessibility | WARNING | MEDIUM | Skip-link Target Should Exist & Be Focusable |
| `ACCESSIBILITY_RULE_ARIA_REQUIRED_ATTR` | accessibility | WARNING | HIGH | Required ARIA Attributes Must Be Provided |
| `ACCESSIBILITY_RULE_ARIA_TEXT` | accessibility | WARNING | HIGH | Role=text Should Have No Focusable Descendants |
| `ACCESSIBILITY_RULE_ARIA_CONDITIONAL_ATTR` | accessibility | WARNING | HIGH | ARIA Attribute Must Be Used As Specified For Role |
| `ACCESSIBILITY_RULE_ARIA_VALID_ATTR_VALUE` | accessibility | WARNING | HIGH | ARIA Attributes Require Valid Values |
| `ACCESSIBILITY_RULE_ARIA_VALID_ATTR` | accessibility | WARNING | HIGH | ARIA Attributes Require Valid Names |
| `ACCESSIBILITY_RULE_ARIA_COMMAND_NAME` | accessibility | WARNING | HIGH | ARIA Commands Require Accessible Name |
| `ACCESSIBILITY_RULE_ARIA_DIALOG_NAME` | accessibility | WARNING | HIGH | ARIA Dialog & Alertdialog Require Accessible Name |
| `ACCESSIBILITY_RULE_ARIA_INPUT_FIELD_NAME` | accessibility | WARNING | HIGH | ARIA Input Fields Require Accessible Name |
| `ACCESSIBILITY_RULE_ARIA_METER_NAME` | accessibility | WARNING | HIGH | ARIA Meter Nodes Require Accessible Name |
| `ACCESSIBILITY_RULE_ARIA_PROGRESSBAR_NAME` | accessibility | WARNING | HIGH | ARIA Progressbar Nodes Require Accessible Name |
| `ACCESSIBILITY_RULE_ARIA_ALLOWED_ROLE` | accessibility | WARNING | LOW | ARIA Role Should Be Appropriate For Element |
| `ACCESSIBILITY_RULE_ARIA_REQUIRED_PARENT` | accessibility | WARNING | HIGH | ARIA Roles Must Be Contained By Required Parent |
| `ACCESSIBILITY_RULE_ARIA_ROLES` | accessibility | WARNING | HIGH | ARIA Roles Require Valid Values |
| `ACCESSIBILITY_RULE_ARIA_TOGGLE_FIELD_NAME` | accessibility | WARNING | HIGH | ARIA Toggle Fields Require Accessible Name |
| `ACCESSIBILITY_RULE_ARIA_TOOLTIP_NAME` | accessibility | WARNING | HIGH | ARIA Tooltip Nodes Require Accessible Name |
| `ACCESSIBILITY_RULE_ARIA_TREEITEM_NAME` | accessibility | WARNING | HIGH | ARIA Treeitem Nodes Require Accessible Name |
| `ACCESSIBILITY_RULE_ARIA_REQUIRED_CHILDREN` | accessibility | WARNING | HIGH | Certain ARIA Roles Must Contain Specific Children |
| `ACCESSIBILITY_RULE_ARIA_DEPRECATED_ROLE` | accessibility | WARNING | LOW | Deprecated ARIA Roles Must Not Be Used |
| `ACCESSIBILITY_RULE_ARIA_BRAILLE_EQUIVALENT` | accessibility | WARNING | HIGH | Aria-braille Require Non-braille Equivalent |
| `ACCESSIBILITY_RULE_ARIA_HIDDEN_FOCUS` | accessibility | WARNING | HIGH | Aria-hidden Elements Contains Focusable Elements |
| `ACCESSIBILITY_RULE_ARIA_HIDDEN_BODY` | accessibility | WARNING | HIGH | Aria-hidden=true Must Not Be Used In <body> |
| `ACCESSIBILITY_RULE_ARIA_PROHIBITED_ATTR` | accessibility | WARNING | HIGH | Elements Must Only Use Permitted ARIA Attributes |
| `ACCESSIBILITY_RULE_ARIA_ALLOWED_ATTR` | accessibility | WARNING | HIGH | Elements Must Use Allowed ARIA Attributes |
| `ACCESSIBILITY_RULE_DUPLICATE_ID_ARIA` | accessibility | WARNING | HIGH | IDs Used In ARIA & Labels Must Be Unique |
| `ACCESSIBILITY_RULE_BYPASS` | accessibility | WARNING | HIGH | Page Requires Means To Bypass Repeated Blocks |
| `ACCESSIBILITY_RULE_REGION` | accessibility | WARNING | MEDIUM | All Page Content Must Be Contained By Landmarks |
| `ACCESSIBILITY_RULE_LANDMARK_ONE_MAIN` | accessibility | WARNING | MEDIUM | Page Requires One Main Landmark |
| `ACCESSIBILITY_RULE_LANDMARK_NO_DUPLICATE_BANNER` | accessibility | WARNING | MEDIUM | Page Must Not Have More Than One Banner Landmark |
| `ACCESSIBILITY_RULE_LANDMARK_BANNER_IS_TOP_LEVEL` | accessibility | WARNING | MEDIUM | Banner Landmark Must Not Be In Another Landmark |
| `ACCESSIBILITY_RULE_LANDMARK_NO_DUPLICATE_CONTENTINFO` | accessibility | WARNING | MEDIUM | Page Must Not Have Multiple Contentinfo Landmarks |
| `ACCESSIBILITY_RULE_LANDMARK_NO_DUPLICATE_MAIN` | accessibility | WARNING | MEDIUM | Page Requires At Most One Main Landmark |
| `ACCESSIBILITY_RULE_LANDMARK_COMPLEMENTARY_IS_TOP_LEVEL` | accessibility | WARNING | MEDIUM | Complementary Landmarks & Asides Must Be Top Level |
| `ACCESSIBILITY_RULE_LANDMARK_CONTENTINFO_IS_TOP_LEVEL` | accessibility | WARNING | MEDIUM | Contentinfo Landmark Must Be Top Level Landmark |
| `ACCESSIBILITY_RULE_LANDMARK_MAIN_IS_TOP_LEVEL` | accessibility | WARNING | MEDIUM | Main Landmark Must Not Be In Another Landmark |
| `ACCESSIBILITY_RULE_LANDMARK_UNIQUE` | accessibility | WARNING | MEDIUM | Landmarks Require Unique Role Or Accessible Name |
| `ACCESSIBILITY_RULE_LABEL` | accessibility | WARNING | HIGH | Form <input> Elements Require Labels |
| `ACCESSIBILITY_RULE_LABEL_TITLE_ONLY` | accessibility | WARNING | HIGH | Form Elements Should Have Visible Label |
| `ACCESSIBILITY_RULE_FORM_FIELD_MULTIPLE_LABELS` | accessibility | WARNING | MEDIUM | Form Field Must Not Have Multiple Label Elements |
| `ACCESSIBILITY_RULE_AUTOCOMPLETE_VALID` | accessibility | WARNING | HIGH | Autocomplete Attribute Must Be Used Correctly |
| `ACCESSIBILITY_RULE_FRAME_TITLE` | accessibility | WARNING | HIGH | Frames Require Title Attribute |
| `ACCESSIBILITY_RULE_FRAME_TITLE_UNIQUE` | accessibility | WARNING | HIGH | Frames Require Unique Title Attribute |
| `ACCESSIBILITY_RULE_FRAME_TESTED` | accessibility | WARNING | HIGH | Frames Should Be Tested With axe-core |
| `ACCESSIBILITY_RULE_FRAME_FOCUSABLE_CONTENT` | accessibility | WARNING | HIGH | Frames With Focusable Content Must Not Use tabindex=-1 |
| `ACCESSIBILITY_RULE_DOCUMENT_TITLE` | accessibility | WARNING | HIGH | Page Must Contain <title> |
| `ACCESSIBILITY_RULE_PAGE_HAS_HEADING_ONE` | accessibility | WARNING | MEDIUM | Page Must Contain <h1> |
| `ACCESSIBILITY_RULE_HEADING_ORDER` | accessibility | WARNING | MEDIUM | Heading Levels Should Only Increase By One |
| `ACCESSIBILITY_RULE_EMPTY_HEADING` | accessibility | WARNING | LOW | Headings Should Not Be Empty |
| `ACCESSIBILITY_RULE_META_VIEWPORT_LARGE` | accessibility | WARNING | LOW | Meta Viewport Should Allow Zoom & Scale Up to 500% |
| `ACCESSIBILITY_RULE_META_VIEWPORT` | accessibility | WARNING | HIGH | Meta Viewport Zoom & Scaling Disabled |
| `ACCESSIBILITY_RULE_HTML_LANG_VALID` | accessibility | WARNING | HIGH | HTML Element Lang Attribute Value Must Be Valid |
| `ACCESSIBILITY_RULE_HTML_HAS_LANG` | accessibility | WARNING | HIGH | HTML Element Requires Lang Attribute |
| `ACCESSIBILITY_RULE_HTML_XML_LANG_MISMATCH` | accessibility | WARNING | MEDIUM | HTML Lang & XML Lang Value Should Match |
| `ACCESSIBILITY_RULE_VALID_LANG` | accessibility | WARNING | HIGH | Lang Attribute Requires Valid Value |
| `ACCESSIBILITY_RULE_META_REFRESH_NO_EXCEPTIONS` | accessibility | WARNING | LOW | Delayed Meta Refresh Must Not Be Used |
| `ACCESSIBILITY_RULE_META_REFRESH` | accessibility | WARNING | HIGH | Timed Meta Refresh Must Not Exist |
| `ACCESSIBILITY_RULE_INPUT_IMAGE_ALT` | accessibility | WARNING | HIGH | Image Button Requires Alternate Text |
| `ACCESSIBILITY_RULE_IMAGE_ALT` | accessibility | WARNING | HIGH | Images Require Alternate Text |
| `ACCESSIBILITY_RULE_OBJECT_ALT` | accessibility | WARNING | HIGH | <object> Elements Require Alternate Text |
| `ACCESSIBILITY_RULE_AREA_ALT` | accessibility | WARNING | HIGH | Active <area> Elements Require Alternate Text |
| `ACCESSIBILITY_RULE_IMAGE_REDUNDANT_ALT` | accessibility | WARNING | LOW | Alt Text Should Not Be Repeated As Text |
| `ACCESSIBILITY_RULE_ROLE_IMG_ALT` | accessibility | WARNING | HIGH | Elements Marked role=img Require Alternate Text |
| `ACCESSIBILITY_RULE_SVG_IMG_ALT` | accessibility | WARNING | HIGH | SVG Images & Graphics Require Accessible Text |
| `ACCESSIBILITY_RULE_SERVER_SIDE_IMAGE_MAP` | accessibility | WARNING | LOW | Server-Side Image Maps Must Not Be Used |
| `ACCESSIBILITY_RULE_VIDEO_CAPTION` | accessibility | WARNING | HIGH | <video> Elements Require <track> For Captions |
| `ACCESSIBILITY_RULE_NO_AUTOPLAY_AUDIO` | accessibility | WARNING | MEDIUM | <video> or <audio> Elements Must Not Auto-play |
| `ACCESSIBILITY_RULE_BUTTON_NAME` | accessibility | WARNING | HIGH | Buttons Require Discernible Text |
| `ACCESSIBILITY_RULE_AVOID_INLINE_SPACING` | accessibility | WARNING | HIGH | Inline Text Spacing Must Be Adjustable |
| `ACCESSIBILITY_RULE_INPUT_BUTTON_NAME` | accessibility | WARNING | HIGH | Input Buttons Require Discernible Text |
| `ACCESSIBILITY_RULE_LINK_IN_TEXT_BLOCK` | accessibility | WARNING | HIGH | Links Must Be Distinguishable |
| `ACCESSIBILITY_RULE_LINK_NAME` | accessibility | WARNING | HIGH | Links Require Discernible Text |
| `ACCESSIBILITY_RULE_IDENTICAL_LINKS_SAME_PURPOSE` | accessibility | WARNING | LOW | Links With Same Accessible Name |
| `ACCESSIBILITY_RULE_SELECT_NAME` | accessibility | WARNING | HIGH | Select Element Requires Accessible Name |
| `ACCESSIBILITY_RULE_SUMMARY_NAME` | accessibility | WARNING | HIGH | Summary Elements Require Discernible Text |
| `ACCESSIBILITY_RULE_MARQUEE` | accessibility | WARNING | HIGH | Deprecated <marquee> Element Must Not Be Used |
| `ACCESSIBILITY_RULE_BLINK` | accessibility | WARNING | HIGH | <blink> Elements Deprecated & Must Not Be Used |
| `ACCESSIBILITY_RULE_COLOR_CONTRAST_ENHANCED` | accessibility | WARNING | HIGH | Text Requires Higher Color Contrast Ratio |
| `ACCESSIBILITY_RULE_COLOR_CONTRAST` | accessibility | WARNING | HIGH | Text Requires Higher Color Contrast to Background |
| `ACCESSIBILITY_RULE_TARGET_SIZE` | accessibility | WARNING | HIGH | Touch Targets Require Sufficient Size & Spacing |
| `ACCESSIBILITY_RULE_NESTED_INTERACTIVE` | accessibility | WARNING | HIGH | Interactive Controls Must Not Be Nested |
| `ACCESSIBILITY_RULE_LISTITEM` | accessibility | WARNING | HIGH | List Items Must Be Contained In List Elements |
| `ACCESSIBILITY_RULE_LIST` | accessibility | WARNING | HIGH | Lists Must Only Contain <li> Content Elements |
| `ACCESSIBILITY_RULE_DEFINITION_LIST` | accessibility | WARNING | HIGH | <dl> Must Only Have Ordered <dt> & <dd> Groups |
| `ACCESSIBILITY_RULE_DLITEM` | accessibility | WARNING | HIGH | <dt> & <dd> Elements Must Be Contained by <dl> |
| `ACCESSIBILITY_RULE_TH_HAS_DATA_CELLS` | accessibility | WARNING | HIGH | <th> Element Requires Associated Data Cells |
| `ACCESSIBILITY_RULE_TD_HEADERS_ATTR` | accessibility | WARNING | HIGH | Table Header Attr Must Refer To Cell In Same Table |
| `ACCESSIBILITY_RULE_EMPTY_TABLE_HEADER` | accessibility | WARNING | LOW | Table Headers Require Discernible Text |
| `ACCESSIBILITY_RULE_TABLE_DUPLICATE_NAME` | accessibility | WARNING | LOW | Table With Identical Summary & Caption Text |
| `ACCESSIBILITY_RULE_SCOPE_ATTR_VALID` | accessibility | WARNING | MEDIUM | Scope Attribute Should Be Used Correctly On Tables |
| `ACCESSIBILITY_RULE_ARIA_TAB_NAME` | accessibility | WARNING | HIGH | ARIA Tab Nodes Must Have An Accessible Name |
| `ACCESSIBILITY_RULE_LABEL_CONTENT_NAME_MISMATCH` | accessibility | WARNING | HIGH | Elements Must Have Their Visible Text As Part Of Their Accessible Name |
| `SOCIAL_OG_MISSING` | social | OPPORTUNITY | LOW | Missing OG Tags |
| `SOCIAL_OG_INCOMPLETE` | social | WARNING | LOW | Incomplete OG Tags |
| `SOCIAL_OG_DUPLICATE_TITLE` | social | WARNING | LOW | Duplicate OG Title |
| `SOCIAL_OG_DUPLICATE_DESCRIPTION` | social | WARNING | LOW | Duplicate OG Description |
| `SOCIAL_OG_MULTIPLE` | social | WARNING | LOW | Multiple OG Tags |
| `SOCIAL_OG_NON_CANONICAL_URL` | social | WARNING | LOW | Non-Canonical OG URL |
| `SOCIAL_OG_IMAGE_NON_200` | social | ISSUE | LOW | Non-200 OG Image URL |
| `SOCIAL_OG_IMAGE_INVALID` | social | ISSUE | LOW | Invalid OG Image |
| `SOCIAL_OG_IMAGE_RELATIVE` | social | ISSUE | LOW | Relative OG Image URL |
| `SOCIAL_OG_IMAGE_OVER_5MB` | social | ISSUE | LOW | OG Image Over 5MB |
| `SOCIAL_OG_IMAGE_INCORRECT_SIZE` | social | WARNING | LOW | OG Image Incorrect Size or Ratio |
| `SOCIAL_OG_OUTSIDE_HEAD` | social | ISSUE | LOW | OG Tags Outside <head> |
| `SOCIAL_X_MISSING` | social | OPPORTUNITY | LOW | Missing X Cards |
| `SOCIAL_X_INCOMPLETE` | social | WARNING | LOW | Incomplete X Cards |
| `SOCIAL_X_DUPLICATE_TITLE` | social | WARNING | LOW | Duplicate X Card Title |
| `SOCIAL_X_DUPLICATE_DESCRIPTION` | social | WARNING | LOW | Duplicate X Card Description |
| `SOCIAL_X_MULTIPLE` | social | WARNING | LOW | Multiple X Cards |
| `SOCIAL_X_USING_PROPERTY` | social | ISSUE | LOW | X Cards Using Property |
| `SOCIAL_X_IMAGE_NON_200` | social | ISSUE | LOW | Non-200 X Card Image URL |
| `SOCIAL_X_IMAGE_INVALID` | social | ISSUE | LOW | Invalid X Card Image |
| `SOCIAL_X_IMAGE_RELATIVE` | social | ISSUE | LOW | Relative X Card Image URL |
| `SOCIAL_X_IMAGE_OVER_5MB` | social | ISSUE | LOW | X Card Image Over 5MB |
| `SOCIAL_X_IMAGE_INCORRECT_SIZE` | social | WARNING | LOW | X Card Image Incorrect Size or Ratio |
| `SOCIAL_X_OUTSIDE_HEAD` | social | ISSUE | LOW | X Cards Outside <head> |

## axe-core rule mapping

| filterKey | axe rule id |
|---|---|
| `ACCESSIBILITY_RULE_ARIA_INPUT_FIELD_NAME` | `aria-input-field-name` |
| `ACCESSIBILITY_RULE_LANDMARK_BANNER_IS_TOP_LEVEL` | `landmark-banner-is-top-level` |
| `ACCESSIBILITY_RULE_SERVER_SIDE_IMAGE_MAP` | `server-side-image-map` |
| `ACCESSIBILITY_RULE_EMPTY_HEADING` | `empty-heading` |
| `ACCESSIBILITY_RULE_ARIA_REQUIRED_PARENT` | `aria-required-parent` |
| `ACCESSIBILITY_RULE_LANDMARK_NO_DUPLICATE_CONTENTINFO` | `landmark-no-duplicate-contentinfo` |
| `ACCESSIBILITY_RULE_INPUT_IMAGE_ALT` | `input-image-alt` |
| `ACCESSIBILITY_RULE_ARIA_CONDITIONAL_ATTR` | `aria-conditional-attr` |
| `ACCESSIBILITY_RULE_META_VIEWPORT` | `meta-viewport` |
| `ACCESSIBILITY_RULE_ARIA_DIALOG_NAME` | `aria-dialog-name` |
| `ACCESSIBILITY_RULE_FRAME_TITLE` | `frame-title` |
| `ACCESSIBILITY_RULE_LANDMARK_MAIN_IS_TOP_LEVEL` | `landmark-main-is-top-level` |
| `ACCESSIBILITY_RULE_ARIA_TEXT` | `aria-text` |
| `ACCESSIBILITY_RULE_LINK_IN_TEXT_BLOCK` | `link-in-text-block` |
| `ACCESSIBILITY_RULE_ARIA_BRAILLE_EQUIVALENT` | `aria-braille-equivalent` |
| `ACCESSIBILITY_RULE_META_REFRESH` | `meta-refresh` |
| `ACCESSIBILITY_RULE_MARQUEE` | `marquee` |
| `ACCESSIBILITY_RULE_TABLE_DUPLICATE_NAME` | `table-duplicate-name` |
| `ACCESSIBILITY_RULE_ARIA_HIDDEN_BODY` | `aria-hidden-body` |
| `ACCESSIBILITY_RULE_HTML_LANG_VALID` | `html-lang-valid` |
| `ACCESSIBILITY_RULE_ARIA_PROGRESSBAR_NAME` | `aria-progressbar-name` |
| `ACCESSIBILITY_RULE_BYPASS` | `bypass` |
| `ACCESSIBILITY_RULE_PAGE_HAS_HEADING_ONE` | `page-has-heading-one` |
| `ACCESSIBILITY_RULE_LINK_NAME` | `link-name` |
| `ACCESSIBILITY_RULE_ARIA_VALID_ATTR_VALUE` | `aria-valid-attr-value` |
| `ACCESSIBILITY_RULE_LANDMARK_CONTENTINFO_IS_TOP_LEVEL` | `landmark-contentinfo-is-top-level` |
| `ACCESSIBILITY_RULE_ARIA_ROLES` | `aria-roles` |
| `ACCESSIBILITY_RULE_FRAME_FOCUSABLE_CONTENT` | `frame-focusable-content` |
| `ACCESSIBILITY_RULE_LANDMARK_NO_DUPLICATE_BANNER` | `landmark-no-duplicate-banner` |
| `ACCESSIBILITY_RULE_IDENTICAL_LINKS_SAME_PURPOSE` | `identical-links-same-purpose` |
| `ACCESSIBILITY_RULE_AVOID_INLINE_SPACING` | `avoid-inline-spacing` |
| `ACCESSIBILITY_RULE_PRESENTATION_ROLE_CONFLICT` | `presentation-role-conflict` |
| `ACCESSIBILITY_RULE_HTML_XML_LANG_MISMATCH` | `html-xml-lang-mismatch` |
| `ACCESSIBILITY_RULE_TARGET_SIZE` | `target-size` |
| `ACCESSIBILITY_RULE_NESTED_INTERACTIVE` | `nested-interactive` |
| `ACCESSIBILITY_RULE_HEADING_ORDER` | `heading-order` |
| `ACCESSIBILITY_RULE_BUTTON_NAME` | `button-name` |
| `ACCESSIBILITY_RULE_ARIA_ALLOWED_ATTR` | `aria-allowed-attr` |
| `ACCESSIBILITY_RULE_FORM_FIELD_MULTIPLE_LABELS` | `form-field-multiple-labels` |
| `ACCESSIBILITY_RULE_SVG_IMG_ALT` | `svg-img-alt` |
| `ACCESSIBILITY_RULE_INPUT_BUTTON_NAME` | `input-button-name` |
| `ACCESSIBILITY_RULE_COLOR_CONTRAST` | `color-contrast` |
| `ACCESSIBILITY_RULE_ARIA_METER_NAME` | `aria-meter-name` |
| `ACCESSIBILITY_RULE_FRAME_TITLE_UNIQUE` | `frame-title-unique` |
| `ACCESSIBILITY_RULE_SUMMARY_NAME` | `summary-name` |
| `ACCESSIBILITY_RULE_DOCUMENT_TITLE` | `document-title` |
| `ACCESSIBILITY_RULE_ARIA_HIDDEN_FOCUS` | `aria-hidden-focus` |
| `ACCESSIBILITY_RULE_COLOR_CONTRAST_ENHANCED` | `color-contrast-enhanced` |
| `ACCESSIBILITY_RULE_TABINDEX` | `tabindex` |
| `ACCESSIBILITY_RULE_ARIA_TREEITEM_NAME` | `aria-treeitem-name` |
| `ACCESSIBILITY_RULE_SKIP_LINK` | `skip-link` |
| `ACCESSIBILITY_RULE_SCOPE_ATTR_VALID` | `scope-attr-valid` |
| `ACCESSIBILITY_RULE_VALID_LANG` | `valid-lang` |
| `ACCESSIBILITY_RULE_ARIA_VALID_ATTR` | `aria-valid-attr` |
| `ACCESSIBILITY_RULE_ARIA_TOOLTIP_NAME` | `aria-tooltip-name` |
| `ACCESSIBILITY_RULE_ARIA_DEPRECATED_ROLE` | `aria-deprecated-role` |
| `ACCESSIBILITY_RULE_LISTITEM` | `listitem` |
| `ACCESSIBILITY_RULE_LANDMARK_NO_DUPLICATE_MAIN` | `landmark-no-duplicate-main` |
| `ACCESSIBILITY_RULE_IMAGE_REDUNDANT_ALT` | `image-redundant-alt` |
| `ACCESSIBILITY_RULE_LIST` | `list` |
| `ACCESSIBILITY_RULE_HTML_HAS_LANG` | `html-has-lang` |
| `ACCESSIBILITY_RULE_ROLE_IMG_ALT` | `role-img-alt` |
| `ACCESSIBILITY_RULE_OBJECT_ALT` | `object-alt` |
| `ACCESSIBILITY_RULE_VIDEO_CAPTION` | `video-caption` |
| `ACCESSIBILITY_RULE_IMAGE_ALT` | `image-alt` |
| `ACCESSIBILITY_RULE_ARIA_REQUIRED_ATTR` | `aria-required-attr` |
| `ACCESSIBILITY_RULE_ACCESSKEYS` | `accesskeys` |
| `ACCESSIBILITY_RULE_ARIA_REQUIRED_CHILDREN` | `aria-required-children` |
| `ACCESSIBILITY_RULE_AREA_ALT` | `area-alt` |
| `ACCESSIBILITY_RULE_TH_HAS_DATA_CELLS` | `th-has-data-cells` |
| `ACCESSIBILITY_RULE_ARIA_COMMAND_NAME` | `aria-command-name` |
| `ACCESSIBILITY_RULE_TD_HEADERS_ATTR` | `td-headers-attr` |
| `ACCESSIBILITY_RULE_DEFINITION_LIST` | `definition-list` |
| `ACCESSIBILITY_RULE_FRAME_TESTED` | `frame-tested` |
| `ACCESSIBILITY_RULE_ARIA_PROHIBITED_ATTR` | `aria-prohibited-attr` |
| `ACCESSIBILITY_RULE_SELECT_NAME` | `select-name` |
| `ACCESSIBILITY_RULE_SCROLLABLE_REGION_FOCUSABLE` | `scrollable-region-focusable` |
| `ACCESSIBILITY_RULE_META_VIEWPORT_LARGE` | `meta-viewport-large` |
| `ACCESSIBILITY_RULE_DUPLICATE_ID_ARIA` | `duplicate-id-aria` |
| `ACCESSIBILITY_RULE_AUTOCOMPLETE_VALID` | `autocomplete-valid` |
| `ACCESSIBILITY_RULE_LABEL` | `label` |
| `ACCESSIBILITY_RULE_REGION` | `region` |
| `ACCESSIBILITY_RULE_BLINK` | `blink` |
| `ACCESSIBILITY_RULE_EMPTY_TABLE_HEADER` | `empty-table-header` |
| `ACCESSIBILITY_RULE_LANDMARK_UNIQUE` | `landmark-unique` |
| `ACCESSIBILITY_RULE_ARIA_ALLOWED_ROLE` | `aria-allowed-role` |
| `ACCESSIBILITY_RULE_DLITEM` | `dlitem` |
| `ACCESSIBILITY_RULE_LANDMARK_ONE_MAIN` | `landmark-one-main` |
| `ACCESSIBILITY_RULE_NO_AUTOPLAY_AUDIO` | `no-autoplay-audio` |
| `ACCESSIBILITY_RULE_LABEL_TITLE_ONLY` | `label-title-only` |
| `ACCESSIBILITY_RULE_LANDMARK_COMPLEMENTARY_IS_TOP_LEVEL` | `landmark-complementary-is-top-level` |
| `ACCESSIBILITY_RULE_META_REFRESH_NO_EXCEPTIONS` | `meta-refresh-no-exceptions` |
| `ACCESSIBILITY_RULE_ARIA_TOGGLE_FIELD_NAME` | `aria-toggle-field-name` |
| `ACCESSIBILITY_RULE_ARIA_TAB_NAME` | `aria-tab-name` |
| `ACCESSIBILITY_RULE_LABEL_CONTENT_NAME_MISMATCH` | `label-content-name-mismatch` |
