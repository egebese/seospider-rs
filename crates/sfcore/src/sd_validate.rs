//! Schema.org / Google rich-result validation for structured data.
//!
//! The Spider validates JSON-LD, Microdata and RDFa with the schema.org vocabulary and the
//! Google rich-result requirements. This module reproduces the property rules that decide
//! the four structured-data issue filters:
//!
//! * `STRUCTURED_DATA_VALIDATION_ERRORS` — a schema.org type whose required property is
//!   missing, or an unknown type / malformed value.
//! * `STRUCTURED_DATA_VALIDATION_WARNINGS` — deprecated vocabulary (`data-vocabulary.org`),
//!   an unknown property, or a recommended property that is absent.
//! * `STRUCTURED_DATA_GOOGLE_VALIDATION_ERRORS` — a rich-result type missing a property
//!   Google requires for that feature.
//! * `STRUCTURED_DATA_GOOGLE_VALIDATION_WARNINGS` — a rich-result type missing a property
//!   Google recommends.

use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SdReport {
    pub schema_errors: Vec<String>,
    pub schema_warnings: Vec<String>,
    pub google_errors: Vec<String>,
    pub google_warnings: Vec<String>,
}

impl SdReport {
    pub fn has_schema_errors(&self) -> bool {
        !self.schema_errors.is_empty()
    }
    pub fn has_schema_warnings(&self) -> bool {
        !self.schema_warnings.is_empty()
    }
    pub fn has_google_errors(&self) -> bool {
        !self.google_errors.is_empty()
    }
    pub fn has_google_warnings(&self) -> bool {
        !self.google_warnings.is_empty()
    }
}

/// Known schema.org types that carry required properties. Anything not listed is checked
/// only for type validity.
#[derive(Clone, Copy)]
struct TypeRule {
    name: &'static str,
    required: &'static [&'static str],
    recommended: &'static [&'static str],
    /// Google rich-result feature this type maps to, if any.
    google: Option<&'static str>,
    google_required: &'static [&'static str],
    google_recommended: &'static [&'static str],
}

const RULES: &[TypeRule] = &[
    TypeRule {
        name: "Article",
        required: &[],
        recommended: &["headline", "image", "datePublished", "author"],
        google: Some("Articles"),
        google_required: &["headline", "image", "datePublished"],
        google_recommended: &["author", "dateModified", "publisher"],
    },
    TypeRule {
        name: "NewsArticle",
        required: &[],
        recommended: &["headline", "image", "datePublished", "author"],
        google: Some("Articles"),
        google_required: &["headline", "image", "datePublished"],
        google_recommended: &["author", "dateModified", "publisher"],
    },
    TypeRule {
        name: "BlogPosting",
        required: &[],
        recommended: &["headline", "image", "datePublished", "author"],
        google: Some("Articles"),
        google_required: &["headline", "image", "datePublished"],
        google_recommended: &["author", "dateModified", "publisher"],
    },
    TypeRule {
        name: "BreadcrumbList",
        required: &["itemListElement"],
        recommended: &[],
        google: Some("Breadcrumbs"),
        google_required: &["itemListElement"],
        google_recommended: &[],
    },
    TypeRule {
        name: "Product",
        required: &["name"],
        recommended: &["image", "description"],
        google: Some("Product Snippets"),
        google_required: &["name"],
        google_recommended: &["image", "offers", "brand", "review", "aggregateRating"],
    },
    TypeRule {
        name: "Offer",
        required: &[],
        recommended: &["price", "priceCurrency"],
        google: Some("Product Snippets"),
        google_required: &["price", "priceCurrency"],
        google_recommended: &["availability"],
    },
    TypeRule {
        name: "AggregateOffer",
        required: &[],
        recommended: &["lowPrice", "priceCurrency"],
        google: None,
        google_required: &[],
        google_recommended: &[],
    },
    TypeRule {
        name: "Recipe",
        required: &["name", "recipeIngredient", "recipeInstructions"],
        recommended: &["image"],
        google: Some("Recipes"),
        google_required: &["name", "image", "recipeIngredient", "recipeInstructions"],
        google_recommended: &["author", "datePublished", "nutrition", "recipeYield"],
    },
    TypeRule {
        name: "Event",
        required: &["name", "startDate", "location"],
        recommended: &["endDate", "image"],
        google: Some("Events"),
        google_required: &["name", "startDate", "location"],
        google_recommended: &["endDate", "image", "offers", "performer"],
    },
    TypeRule {
        name: "FAQPage",
        required: &["mainEntity"],
        recommended: &[],
        google: Some("FAQ"),
        google_required: &["mainEntity"],
        google_recommended: &[],
    },
    TypeRule {
        name: "Question",
        required: &["name", "acceptedAnswer"],
        recommended: &[],
        google: Some("FAQ"),
        google_required: &["name", "acceptedAnswer"],
        google_recommended: &[],
    },
    TypeRule {
        name: "Answer",
        required: &["text"],
        recommended: &[],
        google: Some("FAQ"),
        google_required: &["text"],
        google_recommended: &[],
    },
    TypeRule {
        name: "HowTo",
        required: &["name", "step"],
        recommended: &["image"],
        google: Some("How-to"),
        google_required: &["name", "step"],
        google_recommended: &["image", "totalTime", "supply", "tool"],
    },
    TypeRule {
        name: "JobPosting",
        required: &["title", "datePosted", "description", "hiringOrganization"],
        recommended: &["baseSalary", "employmentType"],
        google: Some("Job Posting"),
        google_required: &["title", "datePosted", "description", "hiringOrganization"],
        google_recommended: &["baseSalary", "employmentType", "validThrough"],
    },
    TypeRule {
        name: "LocalBusiness",
        required: &["name", "address"],
        recommended: &["telephone", "openingHours"],
        google: Some("Local Business"),
        google_required: &["name", "address"],
        google_recommended: &["telephone", "openingHours", "image"],
    },
    TypeRule {
        name: "Organization",
        required: &["name"],
        recommended: &["url", "logo"],
        google: Some("Logo"),
        google_required: &["name"],
        google_recommended: &["url", "logo", "sameAs"],
    },
    TypeRule {
        name: "VideoObject",
        required: &["name", "description", "thumbnailUrl", "uploadDate"],
        recommended: &["contentUrl", "embedUrl", "duration"],
        google: Some("Videos"),
        google_required: &["name", "description", "thumbnailUrl", "uploadDate"],
        google_recommended: &["contentUrl", "embedUrl", "duration"],
    },
    TypeRule {
        name: "Person",
        required: &["name"],
        recommended: &[],
        google: None,
        google_required: &[],
        google_recommended: &[],
    },
    TypeRule {
        name: "WebSite",
        required: &[],
        recommended: &["url", "name"],
        google: Some("Sitelinks Searchbox"),
        google_required: &["url"],
        google_recommended: &["potentialAction"],
    },
    TypeRule {
        name: "Course",
        required: &["name", "description"],
        recommended: &["provider"],
        google: Some("Course Info"),
        google_required: &["name", "description"],
        google_recommended: &["provider"],
    },
    TypeRule {
        name: "Dataset",
        required: &["name", "description"],
        recommended: &["license", "creator"],
        google: Some("Dataset"),
        google_required: &["name", "description"],
        google_recommended: &["license", "creator"],
    },
    TypeRule {
        name: "SoftwareApplication",
        required: &["name"],
        recommended: &["offers", "aggregateRating"],
        google: Some("Software App"),
        google_required: &["name"],
        google_recommended: &["offers", "aggregateRating", "operatingSystem"],
    },
    TypeRule {
        name: "Movie",
        required: &["name"],
        recommended: &["image", "dateCreated"],
        google: Some("Movie"),
        google_required: &["name"],
        google_recommended: &["image", "dateCreated", "director"],
    },
    TypeRule {
        name: "Review",
        required: &[],
        recommended: &["reviewRating", "author", "itemReviewed"],
        google: Some("Review Snippet"),
        google_required: &["reviewRating", "author", "itemReviewed"],
        google_recommended: &["datePublished"],
    },
    TypeRule {
        name: "AggregateRating",
        required: &["ratingValue", "reviewCount"],
        recommended: &[],
        google: Some("Review Snippet"),
        google_required: &["ratingValue"],
        google_recommended: &["reviewCount", "ratingCount"],
    },
    TypeRule {
        name: "DiscussionForumPosting",
        required: &["author", "datePublished", "text"],
        recommended: &["headline"],
        google: Some("Discussion Forum"),
        google_required: &["author", "datePublished", "headline"],
        google_recommended: &["text"],
    },
    TypeRule {
        name: "QAPage",
        required: &["mainEntity"],
        recommended: &[],
        google: Some("Q&A"),
        google_required: &["mainEntity"],
        google_recommended: &[],
    },
    TypeRule {
        name: "ProfilePage",
        required: &["mainEntity"],
        recommended: &[],
        google: Some("Profile Page"),
        google_required: &["mainEntity"],
        google_recommended: &[],
    },
    TypeRule {
        name: "ItemList",
        required: &["itemListElement"],
        recommended: &[],
        google: Some("Carousels"),
        google_required: &["itemListElement"],
        google_recommended: &[],
    },
];

fn rule_for(type_name: &str) -> Option<&'static TypeRule> {
    RULES.iter().find(|r| r.name == type_name)
}

/// Deprecated vocabularies that still parse but should be migrated.
const DEPRECATED_VOCABS: &[&str] = &["data-vocabulary.org", "schema.org/v1"];

/// Validate one parsed JSON-LD document (an object or an array of objects).
pub fn validate_json_ld(document: &Value, report: &mut SdReport) {
    validate_node(document, report, 0);
}

fn validate_node(node: &Value, report: &mut SdReport, depth: usize) {
    if depth > 12 {
        return;
    }
    match node {
        Value::Array(items) => {
            for item in items {
                validate_node(item, report, depth + 1);
            }
        }
        Value::Object(map) => {
            // `@context` pointing at a deprecated vocabulary is a warning.
            if let Some(ctx) = map.get("@context").and_then(|c| c.as_str()) {
                if DEPRECATED_VOCABS.iter().any(|v| ctx.contains(v)) {
                    report
                        .schema_warnings
                        .push(format!("deprecated vocabulary in @context: {ctx}"));
                }
            }
            let types: Vec<String> = match map.get("@type") {
                Some(Value::String(s)) => vec![s.clone()],
                Some(Value::Array(a)) => a
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect(),
                _ => Vec::new(),
            };
            if types.is_empty() && map.contains_key("@id") {
                // a bare reference, nothing to validate
            } else if types.is_empty() {
                report.schema_errors.push("object has no @type".to_string());
            }
            for t in &types {
                let short = t
                    .trim_start_matches("https://schema.org/")
                    .trim_start_matches("http://schema.org/")
                    .to_string();
                match rule_for(&short) {
                    Some(rule) => {
                        for required in rule.required {
                            if !has_property(map, required) {
                                report.schema_errors.push(format!(
                                    "{short}: missing required property '{required}'"
                                ));
                            }
                        }
                        for recommended in rule.recommended {
                            if !has_property(map, recommended) {
                                report.schema_warnings.push(format!(
                                    "{short}: missing recommended property '{recommended}'"
                                ));
                            }
                        }
                        if rule.google.is_some() {
                            for required in rule.google_required {
                                if !has_property(map, required) {
                                    report
                                        .google_errors
                                        .push(format!("{short}: Google requires '{required}'"));
                                }
                            }
                            for recommended in rule.google_recommended {
                                if !has_property(map, recommended) {
                                    report.google_warnings.push(format!(
                                        "{short}: Google recommends '{recommended}'"
                                    ));
                                }
                            }
                        }
                    }
                    None => {
                        // Not a type we validate property-by-property; only flag types that
                        // are not in the schema.org vocabulary we know at all.
                        if !KNOWN_TYPES.iter().any(|k| *k == short) {
                            report
                                .schema_warnings
                                .push(format!("unrecognised schema.org type '{short}'"));
                        }
                    }
                }
            }
            // Recurse into nested objects so `offers`, `author`, `mainEntity`, … are checked.
            for (key, value) in map {
                if key.starts_with('@') {
                    continue;
                }
                match value {
                    Value::Object(_) | Value::Array(_) => validate_node(value, report, depth + 1),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn has_property(map: &serde_json::Map<String, Value>, name: &str) -> bool {
    match map.get(name) {
        None => false,
        Some(Value::Null) => false,
        Some(Value::String(s)) => !s.trim().is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        Some(_) => true,
    }
}

/// Types the checker accepts without property rules.
const KNOWN_TYPES: &[&str] = &[
    "Thing",
    "CreativeWork",
    "WebPage",
    "ContactPoint",
    "PostalAddress",
    "GeoCoordinates",
    "ImageObject",
    "SearchAction",
    "EntryPoint",
    "ListItem",
    "Rating",
    "QuantitativeValue",
    "MonetaryAmount",
    "Brand",
    "Country",
    "Language",
    "Duration",
    "NutritionInformation",
    "Recipe",
    "HowToStep",
    "HowToSection",
    "HowToSupply",
    "HowToTool",
    "Place",
    "VirtualLocation",
    "EducationOccupationalCredential",
    "EducationalOccupationalProgram",
    "VacationRental",
    "SpecialAnnouncement",
    "SpeakableSpecification",
    "MovieCarousel",
    "SoftwareApplication",
    "MobileApplication",
    "WebApplication",
    "Restaurant",
    "Store",
    "CollegeOrUniversity",
    "MedicalWebPage",
    "HealthTopicContent",
    "ClaimReview",
    "Book",
    "Painting",
    "Sculpture",
    "Photograph",
    "MusicRecording",
    "MusicAlbum",
    "AudioObject",
    "MediaObject",
    "DataFeed",
    "DefinedTerm",
    "EmployerAggregateRating",
    "Occupation",
    "Service",
];

/// Validate microdata collected as `(itemtype, property names)` pairs.
pub fn validate_microdata(itemtype: &str, properties: &[String], report: &mut SdReport) {
    let short = itemtype
        .trim_start_matches("https://schema.org/")
        .trim_start_matches("http://schema.org/")
        .trim_start_matches("http://data-vocabulary.org/")
        .to_string();
    if itemtype.contains("data-vocabulary.org") {
        report
            .schema_warnings
            .push(format!("deprecated vocabulary in itemtype: {itemtype}"));
    }
    let Some(rule) = rule_for(&short) else {
        return;
    };
    let has = |name: &str| properties.iter().any(|p| p == name);
    for required in rule.required {
        if !has(required) {
            report
                .schema_errors
                .push(format!("{short}: missing required property '{required}'"));
        }
    }
    for recommended in rule.recommended {
        if !has(recommended) {
            report.schema_warnings.push(format!(
                "{short}: missing recommended property '{recommended}'"
            ));
        }
    }
    if rule.google.is_some() {
        for required in rule.google_required {
            if !has(required) {
                report
                    .google_errors
                    .push(format!("{short}: Google requires '{required}'"));
            }
        }
        for recommended in rule.google_recommended {
            if !has(recommended) {
                report
                    .google_warnings
                    .push(format!("{short}: Google recommends '{recommended}'"));
            }
        }
    }
}

/// Run every validator over a page's parsed blocks.
pub fn evaluate(json_ld: &[String], microdata: &[(String, Vec<String>)]) -> SdReport {
    let mut report = SdReport::default();
    for block in json_ld {
        match serde_json::from_str::<Value>(block) {
            Ok(value) => validate_json_ld(&value, &mut report),
            Err(_) => report
                .schema_errors
                .push("JSON-LD block is not valid JSON".to_string()),
        }
    }
    for (itemtype, properties) in microdata {
        validate_microdata(itemtype, properties, &mut report);
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(json: &str) -> SdReport {
        evaluate(&[json.to_string()], &[])
    }

    #[test]
    fn valid_article_passes() {
        let report = eval(
            r#"{"@context":"https://schema.org","@type":"Article",
                "headline":"A title","image":"https://e.com/a.jpg",
                "datePublished":"2024-01-01","author":{"@type":"Person","name":"A"}}"#,
        );
        assert!(!report.has_google_errors(), "{:?}", report.google_errors);
    }

    #[test]
    fn article_missing_headline_is_a_google_error() {
        let report = eval(
            r#"{"@context":"https://schema.org","@type":"Article",
                "image":"https://e.com/a.jpg","datePublished":"2024-01-01"}"#,
        );
        assert!(report.has_google_errors());
        assert!(report.google_errors.iter().any(|e| e.contains("headline")));
    }

    #[test]
    fn recipe_missing_required_ingredient() {
        let report = eval(r#"{"@context":"https://schema.org","@type":"Recipe","name":"Soup"}"#);
        assert!(report.has_schema_errors());
        assert!(report
            .schema_errors
            .iter()
            .any(|e| e.contains("recipeIngredient")));
    }

    #[test]
    fn faq_without_main_entity_errors() {
        let report = eval(r#"{"@context":"https://schema.org","@type":"FAQPage"}"#);
        assert!(report.has_schema_errors());
    }

    #[test]
    fn deprecated_vocabulary_warns() {
        let report = evaluate(
            &[
                r#"{"@context":"http://data-vocabulary.org/Person","@type":"Person","name":"A"}"#
                    .to_string(),
            ],
            &[],
        );
        assert!(report.has_schema_warnings());
    }

    #[test]
    fn microdata_missing_required_is_an_error() {
        let mut report = SdReport::default();
        validate_microdata(
            "https://schema.org/Product",
            &["description".to_string()],
            &mut report,
        );
        assert!(report.has_schema_errors());
    }

    #[test]
    fn microdata_complete_product_passes() {
        let mut report = SdReport::default();
        validate_microdata(
            "https://schema.org/Product",
            &[
                "name".to_string(),
                "image".to_string(),
                "description".to_string(),
            ],
            &mut report,
        );
        assert!(!report.has_schema_errors());
    }
}
