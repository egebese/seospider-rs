# Configuration

Crawl keys mirror the SEO Spider JSON configuration (camelCase). Unknown keys are ignored; missing keys take the documented default. `sf --config file.json` or `sf_set_config_spider` merge a partial document.

## SpiderCrawlConfig

| key | type | description |
|---|---|---|
| `crawlImages` | boolean | Links from <img>, <picture><source> and <amp-img>; an <a href> to an image is a hyperlink, governed by crawlInternalLinks and crawlExternalLinks. The Images tab needs storeImages as well. With crawlerMode RENDER, false also stops Chrome loading images. |
| `crawlMedia` | boolean | Links from <video> and <audio> and their <source> elements. With crawlerMode RENDER, false also stops Chrome loading them. |
| `crawlCSS` | boolean | Stylesheet and font links. With crawlerMode RENDER, false also stops Chrome loading them, which changes what renders. |
| `crawlJavaScript` | boolean | <script src> links. With crawlerMode RENDER, false also stops Chrome loading scripts, which changes what renders. |
| `crawlSWF` | boolean | <embed src>, whatever its extension, and <param name=\"movie\">. |
| `crawlInternalLinks` | boolean | <a href> links to internal URLs (see internalUrlConfig). False still crawls the start URL, and redirects, canonicals, hreflang, pagination, iframes and sitemaps can still lead to other internal URLs. |
| `crawlExternalLinks` | boolean | <a href> links to external URLs. False also stops every other external URL being requested, whatever links to it: images, CSS, JavaScript, canonicals, redirects, and with crawlerMode RENDER the resources Chrome would load. |
| `followInternalNoFollow` | boolean | Crawl internal <a href> links that are nofollow: rel nofollow, ugc or sponsored, or on a page whose meta robots or X-Robots-Tag says nofollow or none. Nofollow links are stored either way, and other link types are not affected by nofollow. |
| `followExternalNoFollow` | boolean | As followInternalNoFollow, for external <a href> links. |
| `checkLinksOutsideFolder` | boolean | Internal links outside the crawl's scope, that is outside the start folder while internalUrlConfig.crawlOutsideStartFolder is false, or matching no include line, are still requested for their status, without following their links. False drops them unrequested. |
| `requestAuthentication` | boolean | Answers 401 Basic, Digest and other standards-based challenges with the credentials saved in the Spider's authentication settings or given in the URL as user:pass@. The desktop app prompts when it has none; a headless server cannot, so the URL reports its 401. False sends none. A proxy's 407 is answered either way. |
| `alwaysFollowRedirects` | boolean | Follows redirects from URLs whose other links are not followed: past searchDepthLimit, outside the crawl scope, or in list mode. |
| `respectNoindex` | boolean | Noindex pages, by meta robots or X-Robots-Tag noindex or none, are still crawled and their links followed, but are left out of every tab, filter and API request. Sees only the directives extractMetaRobots and extractXRobots collect. |
| `respectCanonical` | boolean | As respectNoindex, for URLs canonicalised to another URL. |
| `storeCanonicals` | boolean | The Canonicals tab and canonical chains need it. |
| `showInternalBlockedByRobots` | boolean | False leaves internal URLs blocked by robots.txt out of every tab and filter, Blocked by Robots.txt included. It also applies with robotsTxtMode IGNORE_AND_REPORT, where those URLs are crawled, though the UI greys it out there. |
| `showExternalBlockedByRobots` | boolean | As showInternalBlockedByRobots, for external URLs. |
| `extractImgSrcSet` | boolean | Reads every srcset candidate on <img> and <picture><source> as an image link. When false, only crawlerMode RENDER reads any, and only those Chrome loads. Needs crawlImages or storeImages. |
| `storeRelNextPrev` | boolean | The Pagination tab, respectRelNextPrev and ignorePaginatedUrlsForDuplicateFilters need it. |
| `respectRelNextPrev` | boolean | As respectNoindex, for URLs with a rel=\"prev\", that is every paginated page but the first. Needs storeRelNextPrev. |
| `crawlerMode` | CrawlerMode | STANDARD (UI: Text Only) reads the HTML as served. RENDER (UI: JavaScript) renders internal pages in headless Chrome and reads the result; external URLs are still fetched as served. AJAX (UI: Old AJAX Crawling Scheme) runs no JavaScript: it only fetches #! URLs as ?_escaped_fragment_=. Rendering fields have no effect outside RENDER. |
| `renderWaitMode` | RenderWaitMode | When a rendered page is captured: PAGE_LOAD at its load event; FIXED_TIMEOUT ajaxTimeoutMillis after that; NETWORK_IDLE once the browser reports the network idle (no requests for 500ms) after it, or ajaxTimeoutMillis at most. |
| `renderWindowRotate` | Boolean | Swaps the configured render window's width and height (landscape/portrait) rather than literally rotating the page. |
| `flattenShadowDomHtml` | boolean | Includes shadow DOM content in the rendered HTML, which is what links, extraction, the hash and storeRenderedHtml read. |
| `flattenIframeHtml` | boolean | Inlines each iframe's document into the rendered HTML; only applies while flattenShadowDomHtml is true. |
| `allowRenderScreenShots` | boolean | Saves a screenshot of each rendered page, for the Rendered Page tab and sf_get_url_screenshot. |
| `storeChromeConsoleLog` | boolean | Records Chrome's console messages and JavaScript errors for each rendered page (UI: Enable JavaScript Error Reporting), for the Chrome Console Log tab and the JS error columns. |
| `webSiteArchiveMode` | WebSiteArchiveMode | Saves each rendered internal page and the resources it loads, in the crawl's own folder: WARC as Web ARChive files, STORE_FILES as files in folders following the URL paths. The folder cannot be set; export it with sf_generate_bulk_export. Needs crawlerMode RENDER, and resizes every page to its full height (renderWindowResizeTimeoutMillis). |
| `storeHreflang` | boolean | The Hreflang tab needs it, and hreflang URLs listed in XML sitemaps are only crawled while it is true. |
| `allowBlobUrls` | boolean | False refuses the blob: URL requests Chrome makes while rendering. Not in the UI. |
| `storeOriginalHtml` | boolean | Keeps each page's HTML as served (UI: Store HTML), for viewing the source, the page source and text exports, and the AI prompt targets that read HTML while crawlerMode is not RENDER. |
| `storeRenderedHtml` | boolean | Keeps each page's rendered HTML (UI: Store Rendered HTML). Only read while crawlerMode is RENDER, where the AI prompt targets that read HTML need it rather than storeOriginalHtml. |
| `storePDF` | boolean | Keeps each PDF and reads its text, which a PDF's word count, its readability and the PDF_CONTENT prompt target need. |
| `extractPDFInfo` | boolean | A PDF's page count, subject, author, and created and modified dates (UI: Extract PDF Properties). |
| `extractPDFLinks` | boolean | Extracts hyperlinks from internal PDFs so they are reported and crawled. When false, PDFs are still requested and report a response code, but their links are ignored. |
| `extractPDFLinkText` | boolean | Records the text of each PDF link; needs extractPDFLinks. |
| `alwaysFollowCanonicals` | boolean | As alwaysFollowRedirects, for canonicals; needs crawlCanonicals. |
| `crawlSitemaps` | boolean | Reads internal XML sitemaps the crawl reaches and crawls the URLs they list. autoDiscoverSitemaps and crawlSpecifiedSitemaps only add sitemaps while this is true. The Sitemaps tab needs it. |
| `autoDiscoverSitemaps` | boolean | Also reads the internal sitemaps named in robots.txt, which is fetched for them even when robotsTxtMode is IGNORE. Only used while crawlSitemaps is true. |
| `crawlSpecifiedSitemaps` | boolean | Also reads the sitemaps in sitemapUrls, alongside any found by autoDiscoverSitemaps. Only used while crawlSitemaps is true. |
| `sitemapUrls` | ArrayList<String> | The sitemaps read while crawlSpecifiedSitemaps is true; send the full list each time. An entry with :// is an absolute URL; any other is a path relative to the crawl start URL, such as /sitemap.xml, so www.example.com/sitemap.xml is a path too. Paths are dropped outside Spider mode, which is the only mode with a single start URL. |
| `robotsTxtMode` | RobotsTxtMode | RESPECT (UI: Respect robots.txt) does not request disallowed URLs; they are reported as blocked while showInternalBlockedByRobots or showExternalBlockedByRobots allows. IGNORE requests everything and reads no robots.txt rules, customRobotsConfig included. IGNORE_AND_REPORT requests disallowed URLs too, and each keeps its response code but is also listed under Blocked by Robots.txt and non-indexabl |
| `respectHsts` | boolean | Once a host has sent a Strict-Transport-Security header, its http URLs are not requested: each reports a 307 HSTS Policy redirect to https, as a browser would. False requests them, so the server's own redirect is reported. |
| `respectSelfRefMetaRefresh` | boolean | Reports a page whose meta refresh points to itself as non-indexable, reason Self Referencing Meta Refresh. Changes no request. |
| `ignoreNonIndexableUrlsForIssues` | boolean | Leaves non-indexable URLs out of issue filters across the tabs, such as missing or duplicate titles, low content and orphan URLs, not only the Issues tab. |
| `ignorePaginatedUrlsForDuplicateFilters` | boolean | Leaves URLs with a rel=\"prev\" out of the exact duplicate filters, for titles, descriptions, headings, social tags and content. Near duplicates are unaffected. No effect while storeRelNextPrev is false. |
| `extractMetaRobots` | boolean | False leaves meta robots tags unread, so a noindex or nofollow there goes unseen: by indexability, respectNoindex, nofollow handling and sitemap exports alike. |
| `extractIndexability` | boolean | Only the Indexability columns. Indexability is worked out either way, so the filters and options that depend on it are unaffected. |
| `extractWordCount` | boolean | The Low Content filter needs it; a PDF's word count also needs storePDF. |
| `extractHashValue` | boolean | An MD5 of each page, of its rendered HTML when crawlerMode is RENDER. The Exact Duplicates filter needs it. |
| `extractPageSize` | boolean | Size, transferred bytes and CO2. The filters on image and document size and on carbon rating need it. |
| `extractLastModified` | boolean | The Last-Modified response header. |
| `extractXRobots` | boolean | As extractMetaRobots, for the X-Robots-Tag header. |
| `extractForms` | boolean | <form> elements; the Security filters on forms need it. |
| `extractSocialMetaTags` | boolean | Open Graph and X card tags. False also stops their images being crawled. |
| `crawlFragmentIdentifiers` | boolean | False strips the #fragment from every URL except AJAX #! URLs. True keeps it, so page#a and page#b are separate URLs, and checks each bookmark exists for the Broken Bookmark filter. |
| `extractHttpHeader` | boolean | Records the request and response headers of internal URLs, for the HTTP Headers tab, columns and exports. |
| `extractCookies` | boolean | Records the cookies internal URLs set, for the Cookies tab and exports; the Cookies count stays 0 while cookieStorage is NONE. With crawlerMode RENDER, false also stops known tracker URLs being crawled. |
| `cookieStorage` | CookieStorageMode | Outside RENDER, PERSISTENT (UI: Persistent) keeps the cookies sites set and sends them back on later requests, and SESSION (UI: Session Only) does not. NONE (UI: Do Not Store) also stops extractCookies recording any, and disables document.cookie when rendering. |
| `calculateReadability` | boolean | Flesch reading ease, sentence count and words per sentence, scored as English whatever the page's language. The Readability Difficult and Very Difficult filters need it. |
| `performHtmlValidation` | boolean | The Validation tab's head and body structure filters need it, and so do the Outside <head> filters on other tabs. |
| `isGreenWebHost` | boolean | Says the site runs on green hosting (UI: Green Hosting Carbon Calculation); nothing checks it. It lowers every URL's CO2, and the Carbon Rating, which only crawlerMode RENDER fills. |
| `assumeHtml` | boolean | Treats a response as HTML when neither its Content-Type header nor a meta tag in it gives a type. A declared type is never overridden. |
| `crawlMobileAltLinks` | boolean | <link rel=\"alternate\"> whose media query targets screen with a max-width of 640px or less, the annotation for a separate mobile URL. |
| `storeMobileAltLinks` | boolean | The Mobile Alternate Link filter needs it. |
| `inspectAccessibility` | boolean | Runs axe-core accessibility tests on internal HTML pages that return 200, for the Accessibility tab. Needs crawlerMode RENDER. |
| `crawlInvalidLinks` | boolean | Crawls links that are not valid URLs, such as hppt://example.com, as written, rather than dropping them. A link with a known non-HTTP scheme such as tel: is dropped either way. |
| `storeUncrawlableLinks` | boolean | Stores URLs found where search engines do not follow links: href on elements other than a, area, link and base, onclick navigation, Angular routerLink, and URLs inside javascript: hrefs. The Links filter Pages With Uncrawlable Internal Outlinks needs it. |
| `storeImages` | boolean |  |
| `storeMedia` | boolean |  |
| `storeCSS` | boolean |  |
| `storeJavaScript` | boolean |  |
| `storeSWF` | boolean |  |
| `storeInternalLinks` | boolean |  |
| `storeExternalLinks` | boolean |  |
| `limitCrawlTotal` | boolean |  |
| `limitSearchDepth` | boolean |  |
| `limitMaxFolderDepth` | boolean |  |
| `limitMaxNumQueryStrings` | boolean |  |
| `crawlCanonicals` | boolean |  |
| `crawlRelNextPrev` | boolean |  |
| `crawlHreflang` | boolean |  |
| `renderWindowConfig` | SpiderRenderWindowConfig |  |
| `crawlAmpHtmlLinks` | boolean |  |
| `storeAmpHtmlLinks` | boolean |  |
| `crawlMetaRefresh` | boolean |  |
| `storeMetaRefresh` | boolean |  |
| `extractPageTitles` | boolean |  |
| `extractMetaDescription` | boolean |  |
| `extractMetaKeywords` | boolean |  |
| `extractH1` | boolean |  |
| `extractH2` | boolean |  |
| `extractTextToCodeRatio` | boolean |  |
| `extractResponseTime` | boolean |  |
| `crawlIframes` | boolean |  |
| `storeIframes` | boolean |  |
| `limitCrawlPerDepth` | boolean |  |
| `limitPerSubdomain` | boolean |  |

## ContentChangeConfig

| key | type | description |
|---|---|---|
| `similarityThreshold` | int | Minimum content similarity percentage (0-100) above which two pages are considered near-duplicates when diffing content changes. |

## ContentConfig

| key | type | description |
|---|---|---|
| `checkAltText` | boolean | Adds image alt text (the alt attribute of img and input elements) to the content. |
| `soft404Phrases` | ArrayList<String> | Case-insensitive phrases that flag an internal HTML page as a soft 404 when one appears in its title, an h1-h6 heading, or content area text of under 500 words. A URL ending /404 is flagged regardless. Replaced wholesale, so to add a phrase send the current list with it; an empty list turns phrase matching off. |
| `includeHiddenContent` | boolean | Whether elements with the HTML hidden attribute count as content. |
| `markdown` | MarkdownConfig |  |

## CrawlAnalysisConfig

| key | type | description |
|---|---|---|
| `autoAnalyse` | boolean | When true, crawl analysis runs automatically at the end of a crawl. When false (the default) the filters and columns it populates stay empty until someone starts analysis from the interface, which cannot be done with a tool - so leaving this false means they stay empty for the whole of an unattended crawl. |
| `disabledAnalysisTasks` | HashSet<String> |  |

## DateRangeConfig

| key | type | description |
|---|---|---|
| `startDate` | LocalDate |  |
| `endDate` | LocalDate |  |

## DefaultGeneralApiConfig

| key | type | description |
|---|---|---|
| `maxResults` | int | Maximum number of API rows to fetch; only enforced when limitMaxResults is true. |
| `crawlResults` | boolean | If true, adds URLs found only in the API data (not linked internally) to the crawl queue, instead of only matching them against already-crawled URLs. |
| `ignoreUrlTrailingSlash` | boolean |  |
| `ignoreUrlCase` | boolean |  |
| `limitMaxResults` | boolean |  |

## DuplicateConfig

| key | type | description |
|---|---|---|
| `nearDuplicateChecking` | boolean | Runs the near-duplicate check. Does nothing unless crawlAnalysisConfig.autoAnalyse is true and 'DuplicateContentCrawlAnalysis' is not disabled. Set it before the crawl starts: the page text it compares is captured while crawling. Adds memory and disk use. |
| `onlyIndexableForDuplicates` | boolean | When true (the default), non-indexable pages are left out of both the exact and near-duplicate checks. |

## EmbeddingFilterInfo

| key | type | description |
|---|---|---|
| `regEx` | String |  |
| `otherRegEx` | String |  |

## EmbeddingsConfig

| key | type | description |
|---|---|---|
| `cosineSimilarityIgnorePaginated` | boolean | Paginated means the page has a rel=\"prev\" link, so the first page of a series is still checked. |
| `lowRelevanceIgnorePaginated` | boolean | See cosineSimilarityIgnorePaginated. |
| `embeddingFilterInfoList` | List<EmbeddingFilterInfo> | Semantic similarity only. A page whose URL matches a rule's regEx is compared only with pages whose URL matches that rule's otherRegEx; the first matching rule applies, and a page matching none is compared with every page. Both are found anywhere in the URL. Replaced wholesale. |
| `enabled` | boolean |  |
| `embeddingPrompt` | EmbeddingPrompt |  |
| `cosineSimilarityEnabled` | boolean |  |
| `cosineSimilarityIndexableOnly` | boolean |  |
| `lowRelevanceEnabled` | boolean |  |
| `lowRelevanceIndexableOnly` | boolean |  |

## HtmlElementListConfig

| key | type | description |
|---|---|---|
| `items` | Set<String> | The complete list: it replaces the current one. Names are letters, digits, hyphens and underscores, starting with a letter or underscore after an optional leading hyphen. |

## HtmlElementListsConfig

| key | type | description |
|---|---|---|
| `htmlElementMode` | HtmlElementMode | EXCLUDE drops each listed element, and everything inside it, from the content. INCLUDE keeps only the listed elements and what they contain, and is refused with nothing listed. An element is listed when its tag, id or classes match an entry in any of the three lists. A mode sent alone applies to the current lists; htmlTags starts as nav and footer. |

## IgnoreWordsConfig

| key | type | description |
|---|---|---|
| `ignoreWords` | Map<String, String> | Words and phrases the spell check accepts, one per line, keyed by the language code a page is checked in (see languageModeData). Replaced wholesale. Case-sensitive, except that a lowercase word also accepts its capitalised form. |

## IssueOverride

| key | type | description |
|---|---|---|
| `disabled` | boolean | When true, this issue is not reported: it is counted as zero URLs, dropped from the Issues tab unless its 'Disabled' view is selected, and left out of the Issues Overview reports and crawl-complete emails. Defaults to false. This hides the issue only - the URLs behind it are still crawled and still appear under the tab filter the issue is based on. |
| `typeOverride` | uk.co.screamingfrog.seospider.au.a.id850207755 | Replaces the issue's built-in type, which decides the icon it is shown with and which of the Issue/Warning/Opportunity totals it is counted in. Omit to keep the built-in type. |
| `priorityOverride` | uk.co.screamingfrog.seospider.au.a.id850912242 | Replaces the issue's built-in priority, which orders it within the Issues tab and its reports. Omit to keep the built-in priority. |

## LanguageModeData

| key | type | description |
|---|---|---|
| `languageMode` | LanguageMode | AUTO checks an HTML page in the language its lang attribute names, and any other page, or one whose language is missing or unsupported, in languageCode. A lang with no supported country takes languageCode's country for the same language, otherwise the language's default (fr: fr-FR). MANUAL checks every page in languageCode. |
| `languageCode` | String | A supported language-COUNTRY code, e.g. en-GB; an unsupported one is refused with the list. |

## LanguageToolConfig

| key | type | description |
|---|---|---|
| `spellCheckEnabled` | boolean |  |
| `grammarCheckEnabled` | boolean |  |
| `ignoreWords` | IgnoreWordsConfig |  |
| `disabledGrammarRules` | Map<String, Set<String>> |  |
| `languageModeData` | LanguageModeData |  |
| `needsRerun` | boolean |  |

## LinksFilterConfig

| key | type | description |
|---|---|---|
| `nonDescriptiveAnchorText` | ArrayList<String> |  |

## MarkdownConfig

| key | type | description |
|---|---|---|
| `includeHiddenElements` | boolean | Whether elements with the HTML hidden attribute are kept in a page's Markdown export. The content area lists apply to the Markdown too; checkAltText and includeHiddenContent do not. |

## RobotsOverride

| key | type | description |
|---|---|---|
| `customRobots` | String | Full contents of the replacement robots.txt. Absent or empty leaves the site with no rules at all, so nothing is disallowed. |
| `overrideEnabled` | boolean |  |

## SegmentInfo

| key | type | description |
|---|---|---|
| `name` | String | Display name for this segment, used to refer to it in the UI, exports and reports, and the name the export tools take to pick one segment out. No two segments in the same list may share a name. |
| `query` | String | Query expression deciding which crawled URLs belong to this segment. Must not be blank.\n\nSyntax - one or more conditions joined by And / Or, where a condition is either:\n    [column] <operator> 'search term'\n    [column] Is Empty\nOperators, each with a symbol alias: Contains (~), Equals (=), Starts With ({), Ends With (}), Greater Than (>), Less Than (<), Matches Regex (:, Java regex syntax), |

## SpiderAhrefsConfig

| key | type | description |
|---|---|---|
| `countryFilter` | AhrefsISO3166Alpha2 | Country every Ahrefs request asks for, as an ISO 3166-1 alpha-2 code: the United Kingdom is GB, not UK. NONE, the default, sends no country. |
| `enabled` | boolean |  |
| `metrics` | ArrayList<AhrefsMetricsItem> |  |
| `volumeMode` | AhrefsVolumeMode |  |

## SpiderConfigExcludeManager

| key | type | description |
|---|---|---|
| `rawExcludeListString` | String | One regex per line, each matching anywhere in the URL unless anchored with ^ or $, e.g. /private/ or \\?sort=. Send the full list each time; \"\" excludes nothing. |

## SpiderConfigLinkPathExcludeManager

| key | type | description |
|---|---|---|
| `rawExcludeListString` | String | One regex per line, each matching anywhere in the link path unless anchored with ^ or $, e.g. /head/ or /footer/. Send the full list each time; \"\" excludes nothing. |

## SpiderConfigPersistableState

| key | type | description |
|---|---|---|
| `userAgentConfig` | SpiderUserAgentConfig |  |
| `ga4Config` | SpiderGA4Config |  |
| `gscConfig` | SpiderGSCConfig |  |
| `majesticConfig` | SpiderMajesticConfig |  |
| `ahrefsConfig` | SpiderAhrefsConfig |  |
| `mozConfig` | SpiderMozConfig |  |
| `sitemapConfig` | SiteMapConfig |  |
| `imagesSitemapConfig` | SiteMapConfig |  |
| `crawlAnalysisConfig` | CrawlAnalysisConfig |  |
| `issueOverridesConfig` | IssueOverridesConfig |  |
| `spiderStructuredDataConfig` | SpiderStructuredDataConfig |  |
| `pageSpeedConfig` | SpiderPageSpeedConfig |  |
| `spiderMode` | SpiderMode |  |
| `languageToolConfig` | LanguageToolConfig |  |
| `gSCUrlInspectionConfig` | SpiderGSCUrlInspectionConfig |  |
| `linksFilterConfig` | LinksFilterConfig |  |

## SpiderCrawlDiffConfig

| key | type | description |
|---|---|---|
| `parityStrategies` | Set<SeoElementFilterKey> |  |
| `ignoreNonIndexableUrls` | boolean |  |
| `urlRewritingConfig` | SpiderURLReWritingConfig |  |

## SpiderCustomLinkPositionConfig

| key | type | description |
|---|---|---|
| `enabled` | boolean | false leaves Link Position blank on every link, and Link Path blank except where linkPathExcludeManager needs it. |
| `testPath` | String | Only previews the rules in the configuration dialog; no effect on the crawl. |
| `definitions` | List<CustomLinkPositionInfo> |  |

## SpiderGA4Config

| key | type | description |
|---|---|---|
| `maxResults` | int | Maximum number of GA4 rows to fetch; only enforced when limitMaxResults is true. |
| `dimensionFilterConfig` | DimensionFilterConfig | Filters GA4 results to a specific segment; value's meaning depends on type (e.g. an audience name when type is AUDIENCE_NAME). |
| `crawlResults` | boolean | If true, adds URLs found only in GA4 data (not linked internally) to the crawl queue, instead of only matching them against already-crawled URLs. |
| `dateRangeConfig` | GoogleDateRangeConfig |  |
| `ignoreUrlTrailingSlash` | boolean |  |
| `ignoreUrlCase` | boolean |  |
| `limitMaxResults` | boolean |  |
| `enabled` | boolean |  |

## SpiderGSCConfig

| key | type | description |
|---|---|---|
| `general` | DefaultGeneralApiConfig | General query settings shared with other Google API integrations (URL matching normalization and result-count limiting). |
| `country` | Iso31661Alpha3CountryCode | ISO 3166-1 alpha-3 (3-letter) country code, e.g. USA, GBR. |
| `type` | ResultsType | Google Search Console search surface to report on: DISCOVER, GOOGLE_NEWS, NEWS, IMAGE, VIDEO, WEB (ALL is deprecated). |
| `filterOperator` | FilterOperator | Determines how searchQueryFilter is matched against the GSC query dimension (e.g. literal substring for CONTAINS, regex for INCLUDING_REGEX/EXCLUDING_REGEX). |
| `searchQueryFilter` | String | Value matched against the GSC query dimension, interpreted according to filterOperator. |
| `dateRangeConfig` | GoogleDateRangeConfig |  |
| `device` | DeviceType |  |
| `enabled` | boolean |  |

## SpiderGSCUrlInspectionConfig

| key | type | description |
|---|---|---|
| `configSelected` | boolean | The Enable URL Inspection tick box. |
| `useMultipleProperties` | boolean | Send each URL to the most specific property the account has for it, among those on the chosen property's domain, so each property's daily quota is used. A URL no other property covers uses the chosen one. |
| `ignoreNonIndexable` | boolean |  |
| `enabledStamp` | boolean |  |

## SpiderInternalURLConfig

| key | type | description |
|---|---|---|
| `rawInternalString` | String | Include: one regex per line, each matching anywhere in the percent-encoded URL unless anchored with ^ or $. When set, an internal URL is crawled only if it matches a line, and a list-mode URL that matches none is skipped. The start URL is always crawled; external URLs are unaffected. Send the full list each time; \"\" includes everything. |
| `crawlOutsideStartFolder` | boolean | False crawls only the start URL's folder: a start of /blog/ or /blog keeps to /blog and below, but a last segment with a dot is a file, so /blog/post.html keeps to /blog/ (UI: Crawl Outside of Start Folder). URLs outside it stay internal and are still checked while crawlConfig.checkLinksOutsideFolder is true, but their links are not followed. |
| `rawUrlsToConsiderInternalString` | String | CDNs: one URL per line, scheme optional, each ending in /, e.g. cdn.example.com/ or example.net/assets/. URLs under an entry, over http or https and with or without www., are internal. Send the full list each time; \"\" removes them all. |
| `searchAllSubdomains` | boolean |  |

## SpiderMajesticConfig

| key | type | description |
|---|---|---|
| `dataSource` | MajesticDataSource | Majestic index every metric is read from: FRESH holds links Majestic has seen recently, HISTORIC its larger long-term one. |
| `enabledColumns` | ArrayList<MajesticMetricsItem> | Majestic metric columns to fetch, each looked up at the level its name ends with (EXACT, HTTP_AND_HTTPS, SUBDOMAIN or DOMAIN). |
| `enabled` | boolean |  |

## SpiderMozConfig

| key | type | description |
|---|---|---|
| `metrics` | List<MozMetricsItem> | The Moz metrics to fetch, one column each. Replaced wholesale, so send every metric you want, not just the ones you are adding; an empty list fetches nothing. While any page-level metric is chosen (PAGE, PAGE_AUTHORITY, LAST_CRAWLED or a *_TO_PAGE), every URL takes one Moz request; subdomain and root-domain metrics alone take at most one per host. BRAND_AUTHORITY adds a request of its own. |
| `enabled` | boolean |  |

## SpiderPageSpeedConfig

| key | type | description |
|---|---|---|
| `metrics` | Set<PageSpeedMetricsItem> | PageSpeed Insights/Lighthouse metrics to fetch per URL; includes lab data (Lighthouse), field data (Chrome UX Report, prefixed LOADING_EXPERIENCE_ for the URL and ORIGIN_ for its origin), and diagnostic/opportunity metrics. |
| `strategy` | PageSpeedStrategy | The Device setting: the device Lighthouse emulates for every URL, whether it runs through the PageSpeed Insights API or locally. |
| `enabled` | boolean |  |

## SpiderPerformanceConfig

| key | type | description |
|---|---|---|
| `autoThrottleEnabled` | boolean | Slow requests to a host that returns 429 or 503, or whose connections time out, honouring its Retry-After. Slow responses are not a signal. When false, a 429 is never retried and a 503 only as crawlConfig.max5xxRetries allows. |
| `pauseCrawlOnHostUnreachable` | boolean | 'Pause crawl if a host stops responding': give up on a host once every request to it has failed without a response for 30 seconds. When false, it is retried with backoff for longer before being given up on. |
| `stopCrawlOnExcessiveRetryAfter` | boolean | Give up on a host that sends a Retry-After longer than 2 minutes. When false, the wait is cut to 2 minutes and the host is asked again. |
| `limitPerformance` | boolean |  |

## SpiderRenderWindowConfig

| key | type | description |
|---|---|---|
| `resizeToContent` | boolean | Resizes the window to the page's full height before the render is captured, then waits crawlConfig.renderWindowResizeTimeoutMillis. |
| `isMobile` | boolean |  |
| `touchEnabled` | boolean |  |

## SpiderSegmentsConfig

| key | type | description |
|---|---|---|
| `segments` | final List<SegmentInfo> | The user-configured segments, at most 250 of them. Applying a config replaces this list wholesale rather than merging into it, so include every segment you want to keep, each with its own idx and name.\n\nSegments are worked out as part of the crawl, so configure them before starting one. Applying a config to a crawl that has already run renames its segments but does not re-run their queries, so a |
| `needsResegment` | boolean |  |

## SpiderStructuredDataConfig

| key | type | description |
|---|---|---|
| `caseSensitiveValidation` | boolean | Off: type and property names, enumeration values and currency, country and language codes are matched ignoring case, so \"product\" passes as Product. On: they must match exactly. |
| `googleValidation` | boolean | Checks against Google's rich result feature requirements. |
| `extractJsonLd` | boolean |  |
| `extractMicrodata` | boolean |  |
| `extractRdfa` | boolean |  |
| `schemaDotOrgValidation` | boolean |  |

## SpiderURLReWritingConfig

| key | type | description |
|---|---|---|
| `convertToHttps` | boolean | Upgrades the http scheme to https; other schemes, and http:// inside the query, are left as linked (UI: Convert HTTP to HTTPS). |
| `wwwMode` | AddRemoveMode | AS_LINKED leaves the host as linked. ADD prefixes www. only to a host with no subdomain under its public suffix (example.com, example.co.uk, not blog.example.com). REMOVE strips a leading www. (UI: www.) |
| `trailingSlashMode` | AddRemoveMode | AS_LINKED leaves the path as linked. ADD appends / unless the last path segment contains a dot, such as /guide.pdf. REMOVE strips one trailing / from any path but the root (UI: Trailing Slash). |
| `convertToLowercase` | boolean | Lowercases the whole URL, query included (UI: Lowercase discovered URLs). |
| `regexRules` | List<SpiderURLRegexRule> | Java regex find-and-replace over the full percent-encoded URL, scheme and host included, replacing every match. Case-sensitive; prefix (?i) to ignore case. Rules run in list order, each on the previous one's output. Replaced wholesale. |
| `removeParameters` | List<String> | Parameter names to strip, from the query and from ;name=value path segments. Matched exactly and case-sensitively, after any lowercasing. Replaced wholesale. Ignored while removeAllParameters is true. |
| `removeAllParameters` | boolean | Strips the whole query and every ;name=value path parameter. |
| `percentEncodingMode` | PercentEncodingMode | Case of the hex digits in percent-escapes: UPPER turns %2f into %2F, and is the default. NONE leaves them as linked. |

## SpiderURLRegexRule

| key | type | description |
|---|---|---|
| `replace` | String | Java replacement text: $1 or ${name} inserts a group, \\$ and \\\\ are a literal $ and \\. Omitted, the match is deleted. |
| `regex` | String |  |

## SpiderUserAgentConfig

| key | type | description |
|---|---|---|
| `robotsUserAgent` | String | Obeys the robots.txt group whose User-agent: line equals this, ignoring case, so Googlebot does not pick a Googlebot-Image group. With no such group the * group is obeyed, and with neither everything is allowed. Only the default token also tries a Googlebot group before *. |
| `userAgent` | String |  |

## id513546046

| key | type | description |
|---|---|---|
| `limitSearchDepth` | boolean |  |
| `searchDepthLimit` | int |  |
| `checkLinksOutsideFolder` | boolean |  |
| `crawlSitemaps` | boolean |  |
| `autoDiscoverSitemaps` | boolean |  |

## id947209894

| key | type | description |
|---|---|---|
| `searchAllSubdomains` | boolean |  |
| `crawlOutsideStartFolder` | boolean |  |

