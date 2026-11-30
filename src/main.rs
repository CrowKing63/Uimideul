
#[path = "popup-card.rs"]
mod popup_card;

use popup_card::{position_from_env, run_popup, Entry, Meaning};


fn entry_dummy() -> Entry {
    Entry {
        word: "따뜻하다".to_string(),
        pos: vec!["형용사".to_string()],
        meanings: vec![
            Meaning {
                definition: "온도가 차가운 정도가 아니어서 만져지거나 느끼기에 훈훈하다.".to_string(),
                example: Some("봄이 오면 날씨가 점점 따뜻해진다.".to_string()),
            },
            Meaning {
                definition: "사람의 태도나 마음 따위가 부드럽고 정겨워서 남에게 안락한 느낌을 준다.".to_string(),
                example: Some("그녀는 늘 따뜻한 말로 아이들을 다독였다.".to_string()),
            },
        ],
        synonyms: vec!["온난하다".to_string(), "온화하다".to_string(), "훈훈하다".to_string()],
        notfound: false,
    }
}

fn entry_many() -> Entry {
    Entry {
        word: "받다".to_string(),
        pos: vec!["동사".to_string(), "형용사".to_string(), "명사".to_string(), "부사".to_string()],
        meanings: vec![
            Meaning { definition: "무엇을 건네받거나 받아들이다.".to_string(), example: Some("그는 편지에서 소식이 들려왔다는 답을 받았다.".to_string()) },
            Meaning { definition: "사실이나 상황을 사실로 받아들이다.".to_string(), example: Some("우리는 결과를 있는 그대로 받아들이기로 했다.".to_string()) },
            Meaning { definition: "벌이나 처벌을 당하다.".to_string(), example: Some("잘못을 저질러 벌금을 받았다.".to_string()) },
            Meaning { definition: "문서나 통지 따위를 전달받다.".to_string(), example: Some("입학 통지를 메신저로 받았다.".to_string()) },
            Meaning { definition: "자격이나 지위를 획득하다.".to_string(), example: Some("그는 마침내 감사의 직함을 받았다.".to_string()) },
            Meaning { definition: "질병이나 영향을 당하다.".to_string(), example: Some("추운 날씨에 감기를 받아 일어나지 못했다.".to_string()) },
            Meaning { definition: "반응이나 평가를 얻다.".to_string(), example: Some("그 말은 관객들로부터 따뜻한 반응을 받았다.".to_string()) },
            Meaning { definition: "그동안의 변화 따위를 받아들이다.".to_string(), example: Some("우리는 변화를 열린 마음으로 받아들이는 법을 배웠다.".to_string()) },
        ],
        synonyms: vec![
            "받아들이다".to_string(), "획득하다".to_string(), "얻다".to_string(), "전달받다".to_string(),
            "수령하다".to_string(), "이수하다".to_string(), "취하다".to_string(), "받다".to_string(),
        ],
        notfound: false,
    }
}

fn entry_none() -> Entry {
    Entry {
        word: "따뜻하다".to_string(),
        pos: vec!["형용사".to_string()],
        meanings: vec![
            Meaning {
                definition: "온도가 차가운 정도가 아니어서 만져지거나 느끼기에 훈훈하다.".to_string(),
                example: Some("봄이 오면 날씨가 점점 따뜻해진다.".to_string()),
            },
        ],
        synonyms: vec![],
        notfound: false,
    }
}

fn current_entry() -> Entry {
    let demo = std::env::var("UIMIDEUL_DEMO").unwrap_or_default().to_ascii_lowercase();
    match demo.as_str() {
        "many" => entry_many(),
        "none" => entry_none(),
        _ => entry_dummy(),
    }
}


fn main() -> eframe::Result<()> {
    let debug = std::env::var("UIMIDEUL_DEBUG").map(|v| v == "1").unwrap_or(false);
    let scroll_hint = std::env::var("UIMIDEUL_SCROLL").ok().and_then(|v| v.parse::<f32>().ok());
    let dark = std::env::var("UIMIDEUL_THEME")
        .map(|v| v.eq_ignore_ascii_case("dark"))
        .unwrap_or(false);

    run_popup(
        "의미들-샘플",
        position_from_env(),
        current_entry(),
        None,
        None,
        "더미 데이터".to_string(),
        debug,
        scroll_hint,
        None,
        dark,
        None,
    )
}
