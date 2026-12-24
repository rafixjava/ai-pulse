use chrono::Utc;
use sqlx::SqlitePool;

use crate::models::{Category, PolicyStatus, Sector};

/// Summary returned by [`seed_entries`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedReport {
    pub inserted: usize,
    pub skipped: usize,
}

struct SeedPolicy {
    country: &'static str,
    country_code: &'static str,
    status: PolicyStatus,
    instrument_type: &'static str,
    issuing_body: &'static str,
}

struct SeedModel {
    company: &'static str,
    model_family: &'static str,
    capabilities: &'static str,
    license: Option<&'static str>,
    release_type: &'static str,
}

struct SeedEntry {
    slug: &'static str,
    title: &'static str,
    summary: &'static str,
    body: &'static str,
    entry_date: &'static str,
    category: Category,
    sector: Option<Sector>,
    source_url: &'static str,
    source_name: &'static str,
    policy: Option<SeedPolicy>,
    model: Option<SeedModel>,
}

/// Insert the verified seed dataset strictly as hidden drafts (`is_draft = 1`, `verified_at = NULL`).
///
/// Idempotency & safety:
/// - Uses `INSERT OR IGNORE` keyed on the unique `slug` column.
/// - Only inserts into `policy_details`, `model_details`, and `entries_fts` when a new row was inserted.
/// - Never modifies or overwrites any existing draft or approved (`is_draft = 0`) entry.
pub async fn seed_entries(pool: &SqlitePool) -> Result<SeedReport, sqlx::Error> {
    let entries = seed_dataset();
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut tx = pool.begin().await?;

    let mut inserted = 0usize;
    let mut skipped = 0usize;

    for item in &entries {
        let sector_str = item.sector.map(Sector::as_str);

        let res = sqlx::query(
            "INSERT OR IGNORE INTO entries (
                slug, title, summary, body, entry_date, category, sector,
                source_url, source_name, is_draft, verified_at, created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 1, NULL, ?, ?)",
        )
        .bind(item.slug)
        .bind(item.title)
        .bind(item.summary)
        .bind(item.body)
        .bind(item.entry_date)
        .bind(item.category.as_str())
        .bind(sector_str)
        .bind(item.source_url)
        .bind(item.source_name)
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await?;

        if res.rows_affected() == 0 {
            skipped += 1;
            continue;
        }

        let entry_id = res.last_insert_rowid();

        let mut country_fts = "";
        let mut company_fts = "";
        let mut capabilities_fts = "";

        if let Some(policy) = &item.policy {
            sqlx::query(
                "INSERT INTO policy_details (
                    entry_id, country, country_code, status, instrument_type, issuing_body
                 ) VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(entry_id)
            .bind(policy.country)
            .bind(policy.country_code)
            .bind(policy.status.as_str())
            .bind(policy.instrument_type)
            .bind(policy.issuing_body)
            .execute(&mut *tx)
            .await?;
            country_fts = policy.country;
        }

        if let Some(model) = &item.model {
            sqlx::query(
                "INSERT INTO model_details (
                    entry_id, company, model_family, capabilities, license, release_type
                 ) VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(entry_id)
            .bind(model.company)
            .bind(model.model_family)
            .bind(model.capabilities)
            .bind(model.license)
            .bind(model.release_type)
            .execute(&mut *tx)
            .await?;
            company_fts = model.company;
            capabilities_fts = model.capabilities;
        }

        sqlx::query(
            "INSERT INTO entries_fts (
                entry_id, title, summary, body, source_name, sector, country, company, capabilities
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(entry_id)
        .bind(item.title)
        .bind(item.summary)
        .bind(item.body)
        .bind(item.source_name)
        .bind(sector_str.unwrap_or(""))
        .bind(country_fts)
        .bind(company_fts)
        .bind(capabilities_fts)
        .execute(&mut *tx)
        .await?;

        inserted += 1;
    }

    tx.commit().await?;

    Ok(SeedReport { inserted, skipped })
}

/// Returns the 30 curated, primary-source seed entries (11 sectors, 10 policies, 9 models).
fn seed_dataset() -> Vec<SeedEntry> {
    vec![
        // ── Sectors (11 entries across all 8 sectors) ─────────────────────────
        SeedEntry {
            slug: "who-lmm-health-ethics-guidance-2024",
            title: "WHO releases ethics and governance guidance for large multi-modal models in health",
            summary: "The World Health Organization issued over 40 recommendations covering clinical, administrative, educational, and research uses of generative LMMs in healthcare.",
            body: "Published 18 January 2024, the guidance builds on WHO's June 2021 AI ethics guidance. It highlights five health use cases (diagnosis and clinical care, patient-guided use, clerical tasks, medical education, and drug research) alongside risks such as inaccurate statements, bias, automation bias, and cybersecurity vulnerabilities.",
            entry_date: "2024-01-18",
            category: Category::Sector,
            sector: Some(Sector::Healthcare),
            source_url: "https://www.who.int/news/item/18-01-2024-who-releases-ai-ethics-and-governance-guidance-for-large-multi-modal-models",
            source_name: "World Health Organization",
            policy: None,
            model: None,
        },
        SeedEntry {
            slug: "fda-882-aiml-medical-devices-2024",
            title: "FDA adds 191 devices, reaching 882 authorized AI/ML-enabled medical devices",
            summary: "The U.S. Food and Drug Administration updated its public list of legally marketed AI/ML-enabled medical devices authorized through 31 March 2024.",
            body: "In its 14 May 2024 roundup, FDA announced it added 191 devices cleared via 510(k), De Novo request, or premarket approval, bringing the listed total to 882 authorized AI/ML-enabled medical devices across medical disciplines.",
            entry_date: "2024-05-14",
            category: Category::Sector,
            sector: Some(Sector::Healthcare),
            source_url: "https://www.fda.gov/news-events/press-announcements/fda-roundup-may-14-2024",
            source_name: "U.S. Food and Drug Administration",
            policy: None,
            model: None,
        },
        SeedEntry {
            slug: "unesco-genai-education-guidance-2023",
            title: "UNESCO publishes first global guidance on generative AI in education and research",
            summary: "UNESCO released human-centred policy guidance recommending data privacy protections and age limits for independent use of generative AI platforms in education.",
            body: "Published 7 September 2023, the guidance examines ethical and policy issues around GenAI and outlines measures for governments and institutions to regulate educational AI tools and integrate them responsibly into curriculum design, teaching, and research.",
            entry_date: "2023-09-07",
            category: Category::Sector,
            sector: Some(Sector::Education),
            source_url: "https://www.unesco.org/en/articles/guidance-generative-ai-education-and-research",
            source_name: "UNESCO",
            policy: None,
            model: None,
        },
        SeedEntry {
            slug: "unesco-ai-competency-framework-students-2024",
            title: "UNESCO releases AI Competency Framework for Students",
            summary: "A global curriculum framework defining 12 AI competencies across four dimensions and three progression levels (Understand, Apply, Create).",
            body: "Published 8 August 2024, the framework helps educators integrate AI learning objectives into official school curricula across a human-centred mindset, ethics of AI, AI techniques and applications, and AI system design.",
            entry_date: "2024-08-08",
            category: Category::Sector,
            sector: Some(Sector::Education),
            source_url: "https://www.unesco.org/en/articles/ai-competency-framework-students",
            source_name: "UNESCO",
            policy: None,
            model: None,
        },
        SeedEntry {
            slug: "github-copilot-general-availability-2022",
            title: "GitHub Copilot becomes generally available to individual developers",
            summary: "Following a 12-month technical preview with over 1.2 million developers, GitHub launched Copilot broadly across major editors.",
            body: "Announced 21 June 2022, GitHub Copilot became available as an editor extension for VS Code, Visual Studio, JetBrains IDEs, and Neovim, free for verified students and maintainers of popular open-source projects. GitHub reported nearly 40% of code in enabled Python files was being written by Copilot.",
            entry_date: "2022-06-21",
            category: Category::Sector,
            sector: Some(Sector::Software),
            source_url: "https://github.blog/news-insights/product-news/github-copilot-is-generally-available-to-all-developers/",
            source_name: "The GitHub Blog",
            policy: None,
            model: None,
        },
        SeedEntry {
            slug: "deepmind-gemini-robotics-2025",
            title: "Google DeepMind introduces Gemini Robotics and Gemini Robotics-ER",
            summary: "Two Gemini 2.0-based models extending multimodal reasoning into physical robot control and embodied spatial reasoning.",
            body: "Announced 12 March 2025, Gemini Robotics adds physical actions as an output modality for dexterous, generalizable robot control, while Gemini Robotics-ER provides spatial reasoning for connecting to low-level controllers. DeepMind also announced a partnership with Apptronik and the ASIMOV safety evaluation dataset.",
            entry_date: "2025-03-12",
            category: Category::Sector,
            sector: Some(Sector::Robotics),
            source_url: "https://deepmind.google/blog/gemini-robotics-brings-ai-into-the-physical-world/",
            source_name: "Google DeepMind",
            policy: None,
            model: None,
        },
        SeedEntry {
            slug: "boe-fca-ai-uk-financial-services-2024",
            title: "Bank of England and FCA report 75% AI adoption in UK financial services",
            summary: "A joint survey of 118 regulated firms found AI use rose from 58% in 2022 to 75% in 2024, with foundation models representing 17% of AI use cases.",
            body: "Published 21 November 2024, the third joint Bank of England and FCA survey found a further 10% of firms planning AI adoption within three years, one third of use cases implemented via third parties, and 84% of firms reporting an accountable person for their AI framework.",
            entry_date: "2024-11-21",
            category: Category::Sector,
            sector: Some(Sector::Finance),
            source_url: "https://www.bankofengland.co.uk/report/2024/artificial-intelligence-in-uk-financial-services-2024",
            source_name: "Bank of England & FCA",
            policy: None,
            model: None,
        },
        SeedEntry {
            slug: "john-deere-autonomous-machines-ces-2025",
            title: "John Deere unveils second-generation autonomous farm machines at CES 2025",
            summary: "Deere expanded its computer-vision and AI autonomy kit to the 9RX tillage tractor, 5ML orchard tractor, quarry dump truck, and commercial mower.",
            body: "Announced 6 January 2025, the second-generation autonomy kit uses 16 cameras in pods on the Autonomous 9RX Tractor for 360-degree field perception and adds lidar sensors on the 5ML Orchard Tractor for dense canopies, managed via Operations Center Mobile.",
            entry_date: "2025-01-06",
            category: Category::Sector,
            sector: Some(Sector::Agriculture),
            source_url: "https://www.deere.com/en-us/john-deere-news/autonomous-9rx",
            source_name: "John Deere",
            policy: None,
            model: None,
        },
        SeedEntry {
            slug: "alphafold-3-google-deepmind-isomorphic-2024",
            title: "Google DeepMind and Isomorphic Labs introduce AlphaFold 3",
            summary: "Published in Nature, AlphaFold 3 models joint 3D structures and interactions across proteins, DNA, RNA, and small-molecule ligands.",
            body: "Announced 8 May 2024 alongside the free non-commercial AlphaFold Server, AlphaFold 3 uses an updated Evoformer and diffusion network. DeepMind reported at least 50% improvement for protein interactions with other molecule types compared with existing prediction methods.",
            entry_date: "2024-05-08",
            category: Category::Sector,
            sector: Some(Sector::Science),
            source_url: "https://blog.google/innovation-and-ai/products/google-deepmind-isomorphic-alphafold-3-ai-model/",
            source_name: "Google Blog",
            policy: None,
            model: None,
        },
        SeedEntry {
            slug: "nobel-prize-chemistry-2024-alphafold2",
            title: "2024 Nobel Prize in Chemistry awarded for AlphaFold2 and protein design",
            summary: "Demis Hassabis and John Jumper shared half of the Nobel Prize in Chemistry for protein structure prediction using AlphaFold2.",
            body: "Announced 9 October 2024 by the Royal Swedish Academy of Sciences, one half of the prize went to David Baker for computational protein design and the other half jointly to Demis Hassabis and John Jumper of Google DeepMind for predicting the structure of virtually all 200 million identified proteins.",
            entry_date: "2024-10-09",
            category: Category::Sector,
            sector: Some(Sector::Science),
            source_url: "https://www.nobelprize.org/prizes/chemistry/2024/press-release/",
            source_name: "NobelPrize.org",
            policy: None,
            model: None,
        },
        SeedEntry {
            slug: "us-dod-directive-3000-09-update-2023",
            title: "U.S. DoD updates Directive 3000.09 on Autonomy in Weapon Systems",
            summary: "The Department of Defense reissued its policy governing autonomous and semi-autonomous weapon systems, aligning AI systems with DoD ethical principles.",
            body: "Announced 25 January 2023, the updated directive requires systems to allow commanders and operators appropriate levels of human judgment over the use of force, comply with the law of war, undergo realistic testing, and align with the DoD AI Ethical Principles and Responsible AI Strategy.",
            entry_date: "2023-01-25",
            category: Category::Sector,
            sector: Some(Sector::Defence),
            source_url: "https://www.war.gov/News/Releases/Release/Article/3278076/dod-announces-update-to-dod-directive-300009-autonomy-in-weapon-systems/",
            source_name: "U.S. Department of Defense / War",
            policy: None,
            model: None,
        },

        // ── Policies (10 entries across 6 jurisdictions & all 5 statuses) ─────
        SeedEntry {
            slug: "bangladesh-national-ai-strategy-2020",
            title: "National Strategy for Artificial Intelligence — Bangladesh (Draft)",
            summary: "ICT Division strategic roadmap setting seven priority sectors and six pillars to build Bangladesh's AI ecosystem over five years.",
            body: "Cover date is 'March 2020' without a specific day (recorded as 2020-03-01). The UNESCO/UNDP 2025 Bangladesh AI Readiness Assessment Report notes this strategy exists in draft format. It identifies public service delivery, manufacturing, agriculture, smart mobility and transportation, skill and education, finance and trade, and health as priority sectors.",
            entry_date: "2020-03-01",
            category: Category::Policy,
            sector: None,
            source_url: "https://objectstorage.ap-dcc-gazipur-1.oraclecloud15.com/n/axvjbnqprylg/b/V2Ministry/o/office-ird/2024/12/2647512d819e4451bfa2a64fce34fee9.pdf",
            source_name: "ICT Division, Government of Bangladesh",
            policy: Some(SeedPolicy {
                country: "Bangladesh",
                country_code: "BD",
                status: PolicyStatus::Proposed,
                instrument_type: "National Strategy",
                issuing_body: "ICT Division",
            }),
            model: None,
        },
        SeedEntry {
            slug: "bangladesh-cyber-security-ordinance-2025",
            title: "Bangladesh Cyber Security Ordinance, 2025 (Ordinance No. 25 of 2025)",
            summary: "Promulgated on 21 May 2025 to replace the Cyber Security Act 2023; subsequently repealed by the Cyber Security Act, 2026 on 10 April 2026.",
            body: "Enacted 21 May 2025 (Ordinance No. 25 of 2025) and later repealed by Act No. 81 of 2026 on 10 April 2026 (recorded entry_date reflects the repeal date per AI Pulse policy-date rules). The UNESCO/UNDP 2025 Bangladesh AI Readiness Assessment Report notes the 2025 Ordinance referenced machine learning, machine vision, and large language models in its digital device scope.",
            entry_date: "2026-04-10",
            category: Category::Policy,
            sector: None,
            source_url: "http://bdlaws.minlaw.gov.bd/act-1538.html",
            source_name: "Laws of Bangladesh (Ministry of Law)",
            policy: Some(SeedPolicy {
                country: "Bangladesh",
                country_code: "BD",
                status: PolicyStatus::Repealed,
                instrument_type: "Ordinance",
                issuing_body: "President of Bangladesh / Ministry of Law",
            }),
            model: None,
        },
        SeedEntry {
            slug: "eu-ai-act-entry-into-force-2024",
            title: "European Artificial Intelligence Act (Regulation EU 2024/1689)",
            summary: "The EU's comprehensive risk-based artificial intelligence regulation entered into force on 1 August 2024.",
            body: "Announced by the European Commission on 1 August 2024, the AI Act establishes a harmonised internal market and risk-based safeguards to protect fundamental rights while supporting AI innovation and investment across the European Union.",
            entry_date: "2024-08-01",
            category: Category::Policy,
            sector: None,
            source_url: "https://digital-strategy.ec.europa.eu/en/news/european-artificial-intelligence-act-comes-force",
            source_name: "European Commission",
            policy: Some(SeedPolicy {
                country: "European Union",
                country_code: "EU",
                status: PolicyStatus::InForce,
                instrument_type: "Regulation",
                issuing_body: "European Parliament & Council",
            }),
            model: None,
        },
        SeedEntry {
            slug: "eu-ai-omnibus-regulation-2026",
            title: "EU AI Omnibus Regulation",
            summary: "Targeted simplification amendments to the EU AI Act entered into force on 27 July 2026, extending high-risk compliance timelines.",
            body: "Proposed on 19 November 2025 as part of the Digital Omnibus package and entering into force on 27 July 2026, the AI Omnibus extends high-risk rules for Annex III systems to 2 December 2027 and Annex I embedded products to 2 August 2028, expands regulatory sandboxes, eases obligations for small mid-cap companies, and bans AI nudification apps.",
            entry_date: "2026-07-27",
            category: Category::Policy,
            sector: None,
            source_url: "https://digital-strategy.ec.europa.eu/en/news/ai-omnibus-enters-force",
            source_name: "European Commission",
            policy: Some(SeedPolicy {
                country: "European Union",
                country_code: "EU",
                status: PolicyStatus::InForce,
                instrument_type: "Regulation",
                issuing_body: "European Commission / EU",
            }),
            model: None,
        },
        SeedEntry {
            slug: "us-nist-ai-rmf-1-0-2023",
            title: "NIST AI Risk Management Framework (AI RMF 1.0)",
            summary: "Voluntary U.S. framework structured around Govern, Map, Measure, and Manage functions to help organizations manage AI risks.",
            body: "Released 26 January 2023 by the National Institute of Standards and Technology alongside the companion AI RMF Playbook, reflecting about 400 sets of formal comments from more than 240 organizations.",
            entry_date: "2023-01-26",
            category: Category::Policy,
            sector: None,
            source_url: "https://www.nist.gov/news-events/news/2023/01/nist-risk-management-framework-aims-improve-trustworthiness-artificial",
            source_name: "NIST",
            policy: Some(SeedPolicy {
                country: "United States",
                country_code: "US",
                status: PolicyStatus::Adopted,
                instrument_type: "Voluntary Framework",
                issuing_body: "NIST (U.S. Dept. of Commerce)",
            }),
            model: None,
        },
        SeedEntry {
            slug: "us-eo-14110-revoked-2025",
            title: "U.S. Executive Order 14110 (Safe, Secure, and Trustworthy AI)",
            summary: "Signed on 30 October 2023 to set federal AI safety and governance standards; revoked on 20 January 2025 by Executive Order 14148.",
            body: "Published in the Federal Register on 1 November 2023 (88 FR 75191) after being signed on 30 October 2023. The Federal Register editor note confirms: 'Revoked by: EO 14148, January 20, 2025.' The recorded entry_date reflects the revocation date.",
            entry_date: "2025-01-20",
            category: Category::Policy,
            sector: None,
            source_url: "https://www.federalregister.gov/documents/2023/11/01/2023-24283/safe-secure-and-trustworthy-development-and-use-of-artificial-intelligence",
            source_name: "Federal Register",
            policy: Some(SeedPolicy {
                country: "United States",
                country_code: "US",
                status: PolicyStatus::Repealed,
                instrument_type: "Executive Order",
                issuing_body: "Executive Office of the President",
            }),
            model: None,
        },
        SeedEntry {
            slug: "us-colorado-sb24-205-2024",
            title: "Colorado SB24-205 (Consumer Protections for Artificial Intelligence)",
            summary: "State act signed on 17 May 2024 requiring developers and deployers of high-risk AI systems to use reasonable care against algorithmic discrimination.",
            body: "Approved by the Governor and enacted as Chapter 198 on 17 May 2024. The bill summary establishes disclosure, risk-management, impact-assessment, and consumer notification duties, with exclusive enforcement by the Colorado Attorney General.",
            entry_date: "2024-05-17",
            category: Category::Policy,
            sector: None,
            source_url: "https://leg.colorado.gov/bills/sb24-205",
            source_name: "Colorado General Assembly",
            policy: Some(SeedPolicy {
                country: "United States",
                country_code: "US",
                status: PolicyStatus::Passed,
                instrument_type: "State Act",
                issuing_body: "Colorado General Assembly",
            }),
            model: None,
        },
        SeedEntry {
            slug: "uk-bletchley-declaration-2023",
            title: "The Bletchley Declaration (AI Safety Summit 2023)",
            summary: "International declaration agreed at Bletchley Park affirming shared understanding and cooperation on frontier AI safety risks.",
            body: "Agreed during the AI Safety Summit on 1–2 November 2023 by 28 countries plus the EU (with New Zealand joining on 23 October 2024). It calls for scientific cooperation, risk-based national policies, and safety testing of frontier AI models.",
            entry_date: "2023-11-01",
            category: Category::Policy,
            sector: None,
            source_url: "https://www.gov.uk/government/publications/ai-safety-summit-2023-the-bletchley-declaration/the-bletchley-declaration-by-countries-attending-the-ai-safety-summit-1-2-november-2023",
            source_name: "GOV.UK",
            policy: Some(SeedPolicy {
                country: "United Kingdom",
                country_code: "GB",
                status: PolicyStatus::Adopted,
                instrument_type: "International Declaration",
                issuing_body: "AI Safety Summit 2023 Participating States",
            }),
            model: None,
        },
        SeedEntry {
            slug: "south-korea-ai-basic-act-2026",
            title: "South Korea AI Basic Act",
            summary: "South Korea's Basic Act on the Development of AI and Establishment of a Trustworthy Foundation took effect on 22 January 2026.",
            body: "Passed by the National Assembly in December 2024 and effective 22 January 2026 (press release published 25 February 2026). It establishes the Presidential Council on National AI Strategy, industry-promotion measures, high-impact AI transparency and safety duties, and a minimum one-year grace period.",
            entry_date: "2026-01-22",
            category: Category::Policy,
            sector: None,
            source_url: "https://www.korea.net/Government/Briefing-Room/Press-Releases/view?articleId=8554&type=O",
            source_name: "Korea.net (Ministry of Science and ICT)",
            policy: Some(SeedPolicy {
                country: "South Korea",
                country_code: "KR",
                status: PolicyStatus::InForce,
                instrument_type: "Act",
                issuing_body: "National Assembly / MSIT",
            }),
            model: None,
        },
        SeedEntry {
            slug: "india-ai-mission-cabinet-approval-2024",
            title: "Cabinet approves IndiaAI Mission",
            summary: "India's Union Cabinet approved a Rs.10,371.92 crore national AI mission covering 10,000+ GPUs, datasets, indigenous models, and safe AI.",
            body: "Approved 7 March 2024 and implemented by the IndiaAI Independent Business Division under Digital India Corporation, organized around seven pillars including Compute Capacity, Innovation Centre, Datasets Platform, Application Development, FutureSkills, Startup Financing, and Safe & Trusted AI.",
            entry_date: "2024-03-07",
            category: Category::Policy,
            sector: None,
            source_url: "https://www.pib.gov.in/PressReleasePage.aspx?PRID=2012355",
            source_name: "Press Information Bureau, India",
            policy: Some(SeedPolicy {
                country: "India",
                country_code: "IN",
                status: PolicyStatus::Adopted,
                instrument_type: "National Mission",
                issuing_body: "Union Cabinet of India",
            }),
            model: None,
        },

        // ── Models (9 major releases) ─────────────────────────────────────────
        SeedEntry {
            slug: "openai-gpt-4-2023",
            title: "GPT-4",
            summary: "OpenAI's large multimodal model accepting image and text inputs and emitting text outputs, with major gains on academic and professional exams.",
            body: "Released 14 March 2023 via ChatGPT and API waitlist (with image input initially in research preview). OpenAI reported a simulated Uniform Bar Exam score around the top 10% of test takers and 86.4% 5-shot MMLU.",
            entry_date: "2023-03-14",
            category: Category::Model,
            sector: None,
            source_url: "https://openai.com/index/gpt-4-research/",
            source_name: "OpenAI",
            policy: None,
            model: Some(SeedModel {
                company: "OpenAI",
                model_family: "GPT",
                capabilities: "multimodal input, reasoning, coding, steerability",
                license: Some("Proprietary"),
                release_type: "Flagship",
            }),
        },
        SeedEntry {
            slug: "google-gemini-1-5-pro-2024",
            title: "Gemini 1.5 Pro",
            summary: "Google's Mixture-of-Experts multimodal model introducing an experimental 1 million token context window across text, video, audio, and code.",
            body: "Announced 15 February 2024 for limited preview via AI Studio and Vertex AI, pairing a standard 128K context window with an experimental 1M token window. Google reported 99% recall in Needle In A Haystack tests up to 1M tokens.",
            entry_date: "2024-02-15",
            category: Category::Model,
            sector: None,
            source_url: "https://blog.google/innovation-and-ai/products/google-gemini-next-generation-model-february-2024/",
            source_name: "Google Blog",
            policy: None,
            model: Some(SeedModel {
                company: "Google DeepMind",
                model_family: "Gemini",
                capabilities: "long context, multimodal, coding, mixture-of-experts",
                license: Some("Proprietary"),
                release_type: "Preview",
            }),
        },
        SeedEntry {
            slug: "anthropic-claude-3-5-sonnet-2024",
            title: "Claude 3.5 Sonnet",
            summary: "Anthropic's first Claude 3.5 model, outperforming Claude 3 Opus at twice the speed with a 200K context window and Artifacts preview.",
            body: "Published 21 June 2024 on Claude.ai, iOS, Anthropic API, Amazon Bedrock, and Vertex AI at $3 per million input tokens and $15 per million output tokens. Anthropic reported 64% on an internal agentic coding evaluation versus 38% for Claude 3 Opus.",
            entry_date: "2024-06-21",
            category: Category::Model,
            sector: None,
            source_url: "https://www.anthropic.com/news/claude-3-5-sonnet",
            source_name: "Anthropic",
            policy: None,
            model: Some(SeedModel {
                company: "Anthropic",
                model_family: "Claude",
                capabilities: "coding, vision, reasoning, Artifacts",
                license: Some("Proprietary"),
                release_type: "Flagship",
            }),
        },
        SeedEntry {
            slug: "meta-llama-3-1-405b-2024",
            title: "Llama 3.1 405B",
            summary: "Meta's 405B-parameter open-weight model with 128K context length, multilingual support across eight languages, and tool use.",
            body: "Released 23 July 2024 alongside upgraded 8B and 70B models. Trained on over 15 trillion tokens using more than 16,000 H100 GPUs, Llama 3.1 includes license updates permitting developers to use outputs to improve other models, plus Llama Guard 3 and Prompt Guard.",
            entry_date: "2024-07-23",
            category: Category::Model,
            sector: None,
            source_url: "https://ai.meta.com/blog/meta-llama-3-1/",
            source_name: "Meta AI",
            policy: None,
            model: Some(SeedModel {
                company: "Meta",
                model_family: "Llama",
                capabilities: "open weights, long context, multilingual, tool use, synthetic data",
                license: Some("Open Weights (Llama 3.1 License)"),
                release_type: "Open-weight",
            }),
        },
        SeedEntry {
            slug: "mistral-large-2-2024",
            title: "Mistral Large 2",
            summary: "Mistral AI's 123B-parameter flagship model with a 128k context window and open weights under the Mistral Research License.",
            body: "Released 24 July 2024 as mistral-large-2407, delivering gains in code generation, mathematics, reasoning, multilingual fluency, and function calling.",
            entry_date: "2024-07-24",
            category: Category::Model,
            sector: None,
            source_url: "https://docs.mistral.ai/resources/release-note/2024-07-24-mistral-large-2-release",
            source_name: "Mistral AI Docs",
            policy: None,
            model: Some(SeedModel {
                company: "Mistral AI",
                model_family: "Mistral Large",
                capabilities: "coding, mathematics, reasoning, multilingual, function calling",
                license: Some("Mistral Research License (MRL)"),
                release_type: "Open-weight",
            }),
        },
        SeedEntry {
            slug: "openai-o1-preview-2024",
            title: "OpenAI o1 (o1-preview)",
            summary: "Reasoning model trained with large-scale reinforcement learning to generate an internal chain of thought before responding.",
            body: "Released 12 September 2024. OpenAI reported o1 solved 74% single-sample (and 83% consensus@64) on AIME 2024 versus 12% for GPT-4o, ranked in the 89th percentile on Codeforces, and surpassed human PhD experts on GPQA diamond.",
            entry_date: "2024-09-12",
            category: Category::Model,
            sector: None,
            source_url: "https://openai.com/index/learning-to-reason-with-llms/",
            source_name: "OpenAI",
            policy: None,
            model: Some(SeedModel {
                company: "OpenAI",
                model_family: "o-series",
                capabilities: "chain-of-thought reasoning, mathematics, coding, science",
                license: Some("Proprietary"),
                release_type: "Reasoning",
            }),
        },
        SeedEntry {
            slug: "google-gemini-2-0-flash-2024",
            title: "Gemini 2.0 Flash",
            summary: "Google DeepMind's experimental Gemini 2.0 Flash model featuring native image/audio output, tool use, and the Multimodal Live API.",
            body: "Introduced 11 December 2024 as Google's model for the agentic era, running 100% on sixth-generation Trillium TPUs. Outperforms Gemini 1.5 Pro on key benchmarks at twice the speed, supporting Project Astra, Project Mariner, and Jules prototypes.",
            entry_date: "2024-12-11",
            category: Category::Model,
            sector: None,
            source_url: "https://blog.google/innovation-and-ai/models-and-research/google-deepmind/google-gemini-ai-update-december-2024/",
            source_name: "Google Blog",
            policy: None,
            model: Some(SeedModel {
                company: "Google DeepMind",
                model_family: "Gemini",
                capabilities: "multimodal output, native tool use, streaming live API, agentic",
                license: Some("Proprietary"),
                release_type: "Experimental",
            }),
        },
        SeedEntry {
            slug: "deepseek-r1-2025",
            title: "DeepSeek-R1",
            summary: "DeepSeek-AI's reasoning LLM demonstrating self-reflection, verification, and dynamic strategy adaptation incentivized via reinforcement learning.",
            body: "Submitted as arXiv:2501.12948 on 22 January 2025 (subsequently revised 4 January 2026 and published in Nature vol. 645, pp. 633-638). Shows emergent reasoning patterns on mathematics, coding competitions, and STEM tasks that can also distill into smaller models.",
            entry_date: "2025-01-22",
            category: Category::Model,
            sector: None,
            source_url: "https://arxiv.org/abs/2501.12948",
            source_name: "arXiv (DeepSeek-AI)",
            policy: None,
            model: Some(SeedModel {
                company: "DeepSeek-AI",
                model_family: "DeepSeek-R1",
                capabilities: "reinforcement-learning reasoning, math, coding, distillation",
                license: None,
                release_type: "Reasoning",
            }),
        },
        SeedEntry {
            slug: "anthropic-claude-3-7-sonnet-2025",
            title: "Claude 3.7 Sonnet",
            summary: "Anthropic's first hybrid reasoning model supporting both standard responses and configurable extended thinking up to 128K output tokens.",
            body: "Published 24 February 2025 alongside the limited research preview of Claude Code, a terminal agentic coding tool. API users can set a thinking token budget while keeping the same pricing as Claude 3.5 Sonnet ($3 input / $15 output per million tokens).",
            entry_date: "2025-02-24",
            category: Category::Model,
            sector: None,
            source_url: "https://www.anthropic.com/news/claude-3-7-sonnet",
            source_name: "Anthropic",
            policy: None,
            model: Some(SeedModel {
                company: "Anthropic",
                model_family: "Claude",
                capabilities: "hybrid reasoning, extended thinking, agentic coding, SWE-bench",
                license: Some("Proprietary"),
                release_type: "Flagship",
            }),
        },
    ]
}
