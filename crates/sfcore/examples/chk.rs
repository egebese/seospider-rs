fn main() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let mut cfg = sfcore::config::SpiderConfig::default();
    cfg.start_urls = vec!["http://localhost:8210/index.html".into()];
    cfg.crawl_images = true; cfg.store_images = true;
    cfg.crawl_javascript = true; cfg.store_javascript = true;
    cfg.crawl_css = true; cfg.store_css = true;
    let mut crawl = rt.block_on(sfcore::crawl::run(cfg.clone(), sfcore::crawl::CrawlMode::Spider, None));
    sfcore::issues::analyze(&mut crawl, &cfg);
    let show = |tab: &str, key: &str| {
        let rows = sfcore::exports::rows_for_filter(&crawl, tab, Some(key));
        let all = sfcore::exports::rows_for_filter(&crawl, tab, Some(&format!("{}_ALL", tab.to_uppercase())))
            .len();
        let names: Vec<String> = rows.iter().map(|p| p.address.rsplit('/').next().unwrap_or("").to_string()).collect();
        println!("{key:26} rows={:2} (tab population={all:2}) same_as_all={:5} {names:?}",
                 rows.len(), rows.len() == all && all > 0);
    };
    for k in ["INTERNAL_ALL","INTERNAL_HTML","INTERNAL_IMAGES","INTERNAL_CSS","INTERNAL_JAVASCRIPT","INTERNAL_PDF","INTERNAL_FONTS","INTERNAL_MEDIA"] {
        show("internal", k);
    }
    println!();
    for k in ["AMP_ALL","AMP_NON_200_BY_STATUS","AMP_MISSING_AMP_TAG"] {
        show("amp", k);
    }
}
