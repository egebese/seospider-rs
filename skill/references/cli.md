# CLI reference

Every flag the original SEO Spider advertises is accepted, plus the agent flows.

```text
Crawl a site, analyse every SEO element, export tabs, run reports and hand the results to an AI agent. Flags match the Screaming Frog CLI.

Usage: sf [OPTIONS] [COMMAND]

Commands:
  crawl         Crawl a site (flags are the same as the top-level form)
  report        Generate a report from a saved crawl
  brief         Build the AI brief for a saved crawl
  spec          List the tabs, filters, issues, reports and CLI options in the spec
  query         Query a saved crawl with a segment expression
  url           URL detail for one URL in a saved crawl
  mcp           Run the MCP server
  api           List or test API connections
  render        Render a URL with headless Chrome and print the rendered HTML
  bulk-exports  Print every bulk export name
  help          Print this message or the help of the given subcommand(s)

Options:
      --crawl <url>
          Start crawling the supplied URL

      --crawl-list <list file>
          Crawl URLs from a list file

      --crawl-sitemap <sitemap url>
          Crawl URLs from a sitemap

      --crawl-sitemap-list <sitemap list file>
          

      --crawl-google-sheet <account sheet url> <account sheet url>
          

      --crawl-comparison <Database Id Database Id> <Database Id Database Id>
          

      --arg-file <path to file>
          

      --task-name <task name>
          

      --project-name <project name>
          

      --google-drive-account <account>
          

      --append-output
          

      --complete-post-crawl-actions
          

      --use-previous-args
          

      --email-on-complete <email addresses>
          

      --email-attachments <spreadsheets>
          

      --save-logs
          

      --use-google-analytics
          

      --config <config>
          JSON config file

      --auth-config <auth-config>
          

      --url <urls>
          Extra start URL (repeatable)

      --output-folder <output>
          

      --export-format <csv|xlsx|json|ndjson|html|gsheet>
          

      --overwrite
          Overwrite files in the output folder

      --timestamped-output
          

      --filename-pattern <pattern>
          

      --save-crawl
          

      --export-tabs <tab:filter[,tab:filter]>
          

      --bulk-export <export[,export]>
          

      --save-report <report[,report]>
          

      --create-sitemap
          

      --create-images-sitemap
          

      --export-custom-summary <column[,column]>
          

      --skip-empty
          

      --consolidate-spreadsheets
          

      --json
          Print the crawl summary as JSON

      --quiet
          Quiet progress output

      --headless
          Run without a UI (always true in this port)

      --render
          JavaScript rendering (headless Chrome)

      --limit <n>
          Limit crawl total

      --depth <n>
          Limit crawl depth

      --threads <n>
          

      --user-agent <ua>
          

      --include <regex>
          

      --exclude <regex>
          

      --segment <name=query>
          

      --respect-noindex
          

      --respect-canonicals
          

      --ignore-robots
          

      --near-duplicates
          

      --readability
          

      --spelling
          Enable spelling & grammar checks (requires a dictionary tool)

      --extract-accessibility
          Static accessibility checks

      --use-pagespeed
          

      --psi-key <key>
          

      --psi-strategy <mobile|desktop>
          

      --use-google-search-console
          

      --use-google-analytics-4
          

      --use-ahrefs
          

      --use-mozscape
          

      --use-majestic
          

      --use-openai
          

      --use-gemini
          

      --use-anthropic
          

      --use-ollama
          

      --ai-prompt <prompt>
          

      --ai-target <TARGET>
          

      --embeddings
          Embed pages and compute semantic similarity

      --semantic-search <query>
          

      --load-crawl <crawl file | Database Id>
          

      --resume-crawl <crawl file | Database Id>
          

      --list-crawls
          

      --pause-crawl <Database Id>
          

      --project-crawl-comparison <project name>
          

      --delete-crawl <Database Id>
          

      --rename-crawl <Id name> <Id name>
          

      --move-crawl <Id project> <Id project>
          

      --create-project <project>
          

      --rename-project <old new> <old new>
          

      --delete-project <project>
          

      --mcp-stdio-server
          

      --mcp-streamable-http-server
          

      --port <port>
          [default: 11435]

      --allowed-directory <dir>
          

      --report <crawl path | Id>
          

      --report-format <html|json|csv>
          

      --brief <crawl path | Id>
          

      --out <file>
          

  -h, --help
          Print help (see a summary with '-h')

  -V, --version
          Print version
```

## Original help text (recorded from the installed 25.2.0 build)

```text
Usage: ScreamingFrogSEOSpider options

Options:
    --arg-file <path to file>
                         Supply command line arguments from the following file

    --crawl <url>
                         Start crawling the supplied URL

    --crawl-list <list file>
                         Start crawling the specified URLs in list mode

    --crawl-sitemap <sitemap url>
                         Start crawling URLs found in the specified sitemap

    --crawl-sitemap-list <sitemap list file>
                         Start crawling URLs found in the specified list of sitemaps

    --crawl-google-sheet <google drive account> <google sheet url>
                         Start crawling URLs found in the specified Google Sheet

    --load-crawl <crawl file | Database Id>
                         Specify the path to a crawl to be loaded or a Database Id

    --resume-crawl <crawl file | Database Id>
                         Specify the path to a crawl to be loaded and resumed, or a
                         Database Id

    --crawl-comparison <Database Id> <Database Id>
                         Perform a crawl comparison between the two supplied crawls. Will
                         use the crawl date to determine which is the current and
                         previous crawls.

    --config <config>
                         Supply a config file for the spider to use

    --auth-config <auth-config>
                         Supply an authentication config file for the spider to use

    --task-name <task name>
                         Option to name this invocation of the SEO Spider. Will be used
                         as the crawl name when in DB storage mode

    --project-name <project name>
                         Option to name the project for this crawl. This will be used as
                         the project name when in DB storage mode. This will be used as
                         the export folder for Google Drive in both Memory and DB storage
                         modes.

    --use-google-analytics <google account> <account> <property> <view> <segment>
                         (Deprecated) Use Google Analytics (Universal) API during crawl.

    --use-google-analytics-4 <google account> <account> <property> <data-stream>
                         Use Google Analytics 4 API during crawl. account, property,
                         view, and data-stream can be names or IDs.

    --use-google-search-console <google account> <website>
                         Use Google Search Console API during crawl

    --use-pagespeed
                         Use PageSpeed API during crawl

    --use-majestic
                         Use Majestic API during crawl

    --use-ahrefs
                         Use Ahrefs API during crawl

    --use-mozscape
                         Use Moz API during crawl

    --use-openai
                         Use OpenAI API during crawl

    --use-gemini
                         Use Gemini API during crawl

    --use-ollama
                         Use Ollama API during crawl

    --use-anthropic
                         Use Anthropic API during crawl

    --headless
                         Run in silent mode without a user interface

    --list-crawls
                         List all DB Mode Crawls

    --pause-crawl <crawl file | Database Id>
                         Pause a DB Mode crawl that is running in another instance, by
                         Database Id or path

    --complete-post-crawl-actions
                         Used with --pause-crawl: have the paused run still produce the
                         exports, reports and emails it was configured for, from what it
                         crawled

    --use-previous-args
                         Used with --resume-crawl: resume using the arguments the crawl
                         was started with, so it still produces what it was configured
                         to. Arguments given here take precedence

    --delete-crawl <Database Id>
                         Delete a DB Mode crawl by Database Id

    --rename-crawl <Database Id> <new crawl name>
                         Rename a DB Mode crawl by Database Id

    --move-crawl <Database Id> <project name>
                         Move a DB Mode crawl into a project

    --create-project <project name>
                         Create a new DB Mode project

    --rename-project <project name> <new project name>
                         Rename a DB Mode project and all crawls in it

    --delete-project <project name>
                         Delete a DB Mode project and all crawls in it

    --output-folder <output>
                         Where to store saved files. Default: current working directory

    --google-drive-account <google account>
                         Google Drive Account for export

    --export-format <csv|xls|xlsx|gsheet>
                         Supply a format to be used for all exports

    --overwrite
                         Overwrite files in output directory

    --timestamped-output
                         Create a timestamped folder in the output directory, and store
                         all output there

    --append-output
                         Append exported data to any existing Google Sheet instead of
                         overwriting it

    --filename-pattern <pattern>
                         Custom filename pattern for exports, e.g.
                         "{domain}_{date}_{report}". Available tokens: {date},
                         {datetime}, {domain}, {crawlname}, {project}, {report}. Default:

    --save-crawl
                         Save the completed crawl

    --export-tabs <tab:filter,...>
                         Supply a comma separated list of tabs to export. You need to
                         specify the tab name and the filter name separated by a colon

    --bulk-export <[submenu:]export,...>
                         Supply a comma separated list of bulk exports to perform. The
                         export names are the same as in the Bulk Export menu in the UI.
                         To access exports in a submenu, use <submenu-name:export-name>

    --save-report <[submenu:]report,...>
                         Supply a comma separated list of reports to save. The report
                         names are the same as in the Report menu in the UI. To access
                         reports in a submenu, use <submenu-name:report-name>

    --create-sitemap
                         Creates a sitemap from the completed crawl

    --create-images-sitemap
                         Creates an images sitemap from the completed crawl

    --export-custom-summary <column[,column...]>
                         Supply a comma separated list of columns to be included in the
                         report. Requires --google-drive-account

    --email-on-complete <email addresses>
                         Supply a comma separated list of email addresses to send an
                         email notification once the crawl has been completed. Please
                         note this must be set up in system configuration first at
                         'Settings > Notifications'.

    --email-attachments <spreadsheets>
                         Supply a comma separated list of arguments matching the (csv
                         only) exports which should be zipped and attached to the
                         notification email. Please note email notifications must be set
                         up in 'Settings > Notifications'

    --consolidate-spreadsheets
                         cli.consolidate_spreadsheets

    --project-crawl-comparison
                         Perform a crawl comparison between the most recent two crawls in
                         the project-name folder

    --skip-empty
                         Don't create files for empty exports/reports

    --mcp-streamable-http-server
                         Enable the SEO Spider inbuilt MCP server using SSE transport

 -h, --help <option>
                         Print this message and exit. Optionally specify an option for
                         more help: bulk-export, export-custom-summary, export-tabs,
                         save-report

    --save-logs <path/to/output/dir>
                         Export debug logs to a zip file. If no directory is provided,
                         defaults to the product directory


```
