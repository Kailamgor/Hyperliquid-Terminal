# Hyperliquid Terminal 2.9.23

Hyperliquid 多圖牆桌面終端（Rust egui + wgpu，單一 exe，Windows 11 x64）。
雙擊 `HyperliquidTerminal.exe` 就開，唔使安裝 runtime。未簽名，SmartScreen 彈提示時撳「其他資訊 → 仍要執行」。

## 今版更新（2.9.23）

- 迷你 toggle 搬去**左下角**，同主窗側欄 toggle 同一位、同一粒 row；切換用**動畫縮放**：視窗縮入 toggle、由 toggle 變大返最大化，睇落係同一個功能連貫動作。
- **當前螢幕**：mini/max 只喺撳嗰個螢幕（1／2／3 號屏邊個撳邊個），唔再固定主螢幕右上角。
- **長按切換**：空格要長按先切換 mini/max，鼠標撳 toggle 都要長按，提示「Hold Space to toggle」，長按期間 toggle 有進度填充。
- 搜尋框加高（字 15px、上下留白），全 app 最細文字 11px 起；文字大小自動／小／中／大逐檔檢查過。
- 修返側欄 **Tab loop**：Tab 循環 Wall→List→Single→Settings（Shift+Tab 反向），唔再喺尾停低（側欄滾輪照舊兩端停）。
- 自動滾動停咗唔顯示下面倒數進度條，開先顯示。

## 功能

- **Wall 多圖牆**：Top24 排名（24h 交易量），格數 1/4/8/24，折線 + 紅綠量柱；主百分比係窗口升跌（標籤點數×TF），24h% 次要。hover 邊格頂部抬頭刷新嗰隻幣。自動滾動 toggle（P 鍵，1/4/8 默認開、24 默認關）。Wall 滾輪折點上 −10 下 +10（60–180），`+`/`-` 鍵同一步長。
- **List 列表**：全市場約 393 幣，1/2/3/4 filter（HL/Crypto/xyz/自選），搜尋、每欄升降序、星號自選、迷你線 + 窗口%。
- **Single 單圖**：純蠟燭迷你交易所，頂部價/24h%/高低/量/窗口%/資金費率/未平倉；滾輪縮放蠟燭 60–180，根數切幣切 TF 保留；右鍵選單、自選星號。
- **通用頂部**：一功能一掣（市場/TF/折點/格數），掣面即當前值，撳或 hover 滾輪轉動；所有滾輪有盡頭（Tab、T、幣名掣全排名 loop 例外）。跑馬燈 Top48，hover 暫停、滾輪捲、撳入單圖。
- **鍵盤**：Tab 切頁循環、長按 Tab cheatsheet、T TF、G 格數、P 自動滾動、L Wall↔List、方向鍵選格 Enter 入單圖、打字開搜尋、Esc 逐步退/長按入設定、長按空格迷你/最大化。
- **迷你模式**：當前螢幕左下角（toggle 同側欄同位），動畫縮放切換，長按空格／長按 toggle 切換（Hold Space to toggle），10 秒輪播（自選優先）、滾輪換幣，最大化返當前螢幕。
- **設定**：格子樣式鋪滿、全部格 hover 滾輪調整（唔捲成頁）、toggle 擺最右、數值預設 + 自定 block、凍結抬頭 + Hold to confirm 長按套用。語言中英、亮/暗/跟系統、主題色、字體大小。
- **數據**：SQLite 緩存（保留 30/90/180/無限，顯示用量），預載全市場 × 全部 TF、當前頁附近優先、節流避 429；載入格排隊頭。狀態即時/舊數據分明。
- **按版本號更新**：側欄版本號檢查 GitHub Release（`Kailamgor/Hyperliquid-Terminal`），有新版撳下載、再撳重啟自我替換。Release 資產要附裸 `HyperliquidTerminal.exe` + Win11 zip。
- 啟動 log 喺 exe 旁邊 `hyperliquid-terminal.log`；無 log 多數係 SmartScreen/防毒攔截。

## 自己編譯

需要 rustup + MSVC Build Tools。雙擊 `build.bat`（CRLF + 純 ASCII），或 `cargo build --release`，產物喺 `target\release\`。
