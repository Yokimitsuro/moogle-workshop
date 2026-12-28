//! The letters of the Japanese version. The most common have one byte and the rest have two.

use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EncodedCharacter {
    Single(u8),
    Double([u8; 2]),
}

const KANA: &str = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをんがぎぐげござじずぜぞだぢづでどばびぶべぼぱぴぷぺぽぁぃぅぇぉゃゅょっアイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミ";

const TABLE_19: &str = "ムメモヤユヨラリルレロワヲンガギグゲゴザジズゼゾダヂヅデドバビブベボヴパピプペポァィゥェォャュョッ端子接続正常発生使用専付属取扱説明書指示従修復下空容量不足以上必要開始本魔石晶結大紋盾凍透燃水気炎士守証吹闘力木人飲過丸騎去魚剣荒氏杖束太鳥導布風満約源出実海思王自名喚召地家火森皆許恐古轟魂臭章雲雪然達嘆潰瓜伝怒悲怖鳴免雷林様巻片翼天??亡者囚封印迷東棟西冥_???事典匹貓姬規失敗神箱兵教跡率組造図情多報分由立具星質流替役優雄連判斷共有工改考強好消求捨收順助身轉同渡錄的直運英距驚惠系効鉱三止字狀心振絕線像打態彈";
const TABLE_1A: &str = "珍投当內配白半費文枚在通特択動備武類覽技陸押換起经裝種殊作初主視員引泳活寄材全增速短倒落料形中表間敵來丘見橋黑原船長道秘闇数变化時高型段食登場賊入飛少最行回持成合手防御擊攻法耐久一度低超操縦性調整遠複機能追加前方向部小定屋居隱奧遺暗安淵園胃江館犬客験穴会口窟広宮庫峽研究棺鬼計巻虛基果球界交休街議群岩月拷逆獄後所宿赤私室斎層草砂深倉集敷世息想女城蔵乗島竹滝通置底沈庭潮吊袋腸扉堂洞殿台沼難浜辺壁宝破腹氷拝噴崩番漠物墓密門默問遊谷離路裏綠廊楼牢礼巨樹意俺降壊今急光怪凶舵近確旗減画昇青左色捜先勝選受次丈点注他知体駄";
const TABLE_1B: &str = "何吞返夫僕暴面目無待戾認電切完了保既可込決新差商設削除獣值抜仲品未読野右素個移位憶器更記期観級現外送梱包謁礎格納盤信枢港号死山薬砦市店護住処廃墟試練埋営関村尾根頂場玉座______αβγ二四五六七几九零壱弐參百式號駅宅町車塔階絡狭象存渓建製施忘却桟停泊摩災床滅危波岸話再彼姿聞言戦隊着国進訪服救残帰元呪幻得逃解貸金囲探脱協男到帝都相頼盗影代宰緒皇血妃任放誰財務捕声終越閉聾平杯窓騒音償ヶ準葉告父喜習々犯勢吉違真胸険催途日届友狙和突奪軍棒娘抱景異恋応映略支顔命別呼散叩感提揺荷挑駆談銅味慣謎笑博輝畑宣況泥早演悩川弱";
const TABLE_1C: &str = "係資張希非如迎軽暮派旅責督退縮頭謝貸曲偉並借継絵伏治功与楽望殺親美勇染眠走契隙拠討拒族歌良夢預覚価予争惑儀贈為崖周板穏割術誕伐疲渉狼互煙夜因爆嵐漂固砲側看抑絆末紡誘歪貫柱黄昏旋律辿混沌創祭壇精妖買吸克歴歩北対司夏静帯師反総限売利秒写響委両角列菓補販各桜虹紫年禁灰超矢触重十充仮霊幽拾符冒第件背綱負花匠標頑射紙柄制峠困範陣君倍奏躍昨簡網願奇便浮郊単侵域叫詳索検渦幕官項念還題没描令→←♪艦聖竜龍忍苦評仕賢距&採鉱坑積夕錬斬霸一編語条理拡央冠極烈abcdefghijklmnopqrstuvwxyz欲兜限臨威乱故郷悪";

fn secondary() -> &'static BTreeMap<char, [u8; 2]> {
    static MAP: OnceLock<BTreeMap<char, [u8; 2]>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = BTreeMap::new();
        for (prefix, table) in [
            (0x19, TABLE_19),
            (0x1a, TABLE_1A),
            (0x1b, TABLE_1B),
            (0x1c, TABLE_1C),
        ] {
            debug_assert_eq!(table.chars().count(), 256);
            for (index, character) in table.chars().enumerate() {
                if character != '?' && character != '_' {
                    map.entry(character).or_insert([prefix, index as u8]);
                }
            }
        }
        map
    })
}

pub(crate) fn encode_character(character: char) -> Option<EncodedCharacter> {
    let direct = if character.is_ascii_uppercase() {
        Some(0x2e + (character as u8 - b'A'))
    } else if character.is_ascii_digit() {
        Some(0x21 + (character as u8 - b'0'))
    } else if let Some(index) = KANA.chars().position(|candidate| candidate == character) {
        Some(0x90 + index as u8)
    } else {
        Some(match character {
            ' ' => 0x01,
            '\n' => 0x02,
            '⬛' => 0x20,
            '+' => 0x2b,
            '−' => 0x2c,
            'ₓ' => 0x2d,
            '!' => 0x48,
            '?' => 0x49,
            '%' => 0x4a,
            '/' => 0x4b,
            '※' => 0x4c,
            '、' => 0x4d,
            '。' => 0x4e,
            '.' => 0x4f,
            ',' => 0x50,
            '·' => 0x51,
            ':' => 0x52,
            '…' => 0x53,
            '-' => 0x54,
            'ー' => 0x55,
            '〜' => 0x56,
            '\'' => 0x57,
            '‟' => 0x58,
            '„' => 0x59,
            '(' => 0x5a,
            ')' => 0x5b,
            '「' => 0x5c,
            '」' => 0x5d,
            '『' => 0x5e,
            '』' => 0x5f,
            '“' => 0x60,
            '”' => 0x61,
            '[' => 0x62,
            ']' => 0x63,
            '<' => 0x64,
            '>' => 0x65,
            '–' => 0x67,
            '⤷' => 0x68,
            '⇾' => 0x69,
            '⇽' => 0x6a,
            '♩' => 0x6b,
            '全' => 0x6c,
            '合' => 0x6d,
            '成' => 0x6e,
            '半' => 0x6f,
            '◯' => 0x70,
            '✕' => 0x71,
            '△' => 0x72,
            '☐' => 0x73,
            '▴' => 0x74,
            '▾' => 0x75,
            '▸' => 0x76,
            '◂' => 0x77,
            '⭑' => 0x82,
            '⭒' => 0x83,
            'o' => 0x89,
            'n' => 0x8a,
            'r' => 0x8b,
            '前' => 0x8d,
            '選' => 0x8e,
            '一' => 0x8f,
            _ => {
                return secondary()
                    .get(&character)
                    .copied()
                    .map(EncodedCharacter::Double);
            }
        })
    };
    direct.map(EncodedCharacter::Single)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_tables_are_complete_and_representative_codes_are_stable() {
        assert_eq!(KANA.chars().count(), 112);
        for table in [TABLE_19, TABLE_1A, TABLE_1B, TABLE_1C] {
            assert_eq!(table.chars().count(), 256);
        }
        assert_eq!(
            encode_character('ロ'),
            Some(EncodedCharacter::Double([0x19, 0x0a]))
        );
        assert_eq!(
            encode_character('ビ'),
            Some(EncodedCharacter::Double([0x19, 0x1e]))
        );
        assert_eq!(
            encode_character('珍'),
            Some(EncodedCharacter::Double([0x1a, 0x00]))
        );
        assert_eq!(
            encode_character('何'),
            Some(EncodedCharacter::Double([0x1b, 0x00]))
        );
        assert_eq!(
            encode_character('係'),
            Some(EncodedCharacter::Double([0x1c, 0x00]))
        );
        assert_eq!(encode_character('_'), None);
    }
}
