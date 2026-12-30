// Each entry is authored in zh-CN, en-US, ja-JP and ko-KR, in that order.
const tags = ['zh-CN', 'en-US', 'ja-JP', 'ko-KR'];
const languages = ['简体中文', 'English', '日本語', '한국어'];
const labels = String.raw`
drop|想让我帮你做什么？|What can I help with?|何をお手伝いしましょうか？|어떤 일을 도와드릴까요?
placeholder|说说你想怎么处理表格，或把文件拖到这里|Describe a spreadsheet task or drop a file here|表でやりたいことを入力するか、ファイルをドロップ|표에서 할 일을 말하거나 파일을 여기로 끌어오세요
formats|可拖入 XLSX、CSV、TSV|Drop XLSX, CSV or TSV|XLSX・CSV・TSV 対応|XLSX, CSV, TSV 지원
practice|用示例试试|Try a sample task|サンプルで試す|예제로 체험하기
speak|说话|Speak|話す|말하기
tryRanking|不含运费，一共卖了多少钱？哪款商品销售额最高？|Which products lead total sales?|送料抜きの売上合計と一番売れた商品は？|총 매출과 상품별 매출 순위는?
tryShipping|发货前帮我检查订单，拿不准的先问我|Check these orders before shipping|発送前に注文を確認して|발송 준비 전에 주문을 확인해 줘
tryLookup|按货号从另一张表补全品名和单价|Fill names and prices from another sheet|別シートから商品名と単価を補う|다른 시트에서 상품명과 단가 채우기
intro|手动选择文件或拖入 XLSX、CSV、TSV。修改先保存在草稿中。|Pick or drop an XLSX, CSV or TSV file. Changes start as a draft.|XLSX、CSV、TSV を選択またはドロップ。編集はまず下書きに反映されます。|XLSX, CSV, TSV 파일을 선택하거나 끌어오세요. 수정은 초안에만 반영돼요.
tryModel|请模型理解|Ask AI|AI に聞く|AI에 요청
localLimit|这句话我还没听懂。可让模型看看指令和表头，发送前会请你确认。|I couldn't match that locally. You can share the task and headers with AI after review.|端末で解釈できませんでした。指示と見出しを確認してから AI に送れます。|기기에서 이해하지 못했어요. 보낼 내용과 열 이름을 확인한 뒤 AI에 질문할 수 있어요.
aiOne|让 {0} 帮忙|Ask {0}|{0} に相談|{0}에 질문
aiHint|发送前核对内容|Review before sending|送信前に確認|전송 전 확인
proposalTitle|准备修改 {0} 格|Preview · {0} cells|変更予定 · {0} セル|수정 예정 · {0}개 셀
proposalHint|确认前不会改动草稿|Your draft stays unchanged until you apply|適用するまで下書きは変わりません|적용 전까지 초안은 그대로예요
inspectPlan|核对步骤|View steps|手順を確認|단계 확인
applyDraft|应用到草稿|Apply to draft|下書きに適用|초안에 적용
discardPlan|放弃方案|Discard|破棄|취소
proposalExplain|下方各列展示一处改动示例。确认后可撤销，原文件保持不变。|One example per column. You can undo after applying. Your file stays untouched.|各列の変更例です。適用後に元に戻せます。元ファイルは変更されません。|열마다 변경 예시 하나를 보여드려요. 적용 후 실행 취소할 수 있으며 원본은 바뀌지 않아요.
proposalSaved|已应用到草稿，可撤销|Applied to draft. Undo is available.|下書きに適用しました。元に戻せます。|초안에 적용했어요. 실행 취소할 수 있어요.
needContext|还需要你确认|One more detail|確認したいこと|확인이 필요해요
pointUnits|试试问「这款卖了几件？」|Ask about the selected product|選択した商品について質問|선택한 상품에 관해 질문하세요
pointSales|试试问「这款卖了多少钱？」|Ask about the selected product|選択した商品について質問|선택한 상품에 관해 질문하세요
pickProduct|点一下排行里的具体商品，再问这款卖了几件。|Select a product in the ranking first.|ランキングで商品を選択してください。|순위에서 상품을 먼저 선택하세요.
otherFilter|当前结果有筛选条件。请先取消筛选，或把条件和商品一起说明。|Clear the filter first or specify both constraints.|まず絞り込みを解除するか、両方の条件を指定してください。|먼저 필터를 지우거나 두 조건을 모두 입력하세요.
answerHint|继续追问，或说说下一步|Ask a follow-up or describe the next step|続けて質問するか、次の作業を入力|이어 질문하거나 다음 단계를 알려 주세요
answerFill|补充你的要求，发送前仍可核对|Add a detail. Review before sending.|補足を入力。送信前に確認できます|추가로 알려 주세요. 보내기 전에 확인할 수 있어요
askContext|上次要求　{0}\n需要确认　{1}\n我的补充　{2}|Previous request　{0}\nClarification　{1}\nMy reply　{2}|前の依頼　{0}\n確認　{1}\n回答　{2}|이전 요청　{0}\n확인　{1}\n답변　{2}
queryEdit|这是查询，模型却建议修改表格。已拦下，可以换个说法再问。|This question returned an edit. It was blocked. Try rephrasing.|質問への変更提案をブロックしました。言い換えてください。|질문에 대한 편집 제안을 차단했어요. 다른 표현으로 질문하세요.
querySum|合计|Total|合計|합계
queryCount|符合条件的行|Matching rows|該当行|일치하는 행
queryBy|按{0}统计|By {0}|{0}別|{0}별
queryScope|计入 {0} 行|{0} rows included|{0} 行を集計|{0}개 행 집계
queryExcluded|另有 {0} 行无法计入|{0} rows skipped|{0} 行は集計対象外|집계할 수 없는 행 {0}개
queryReason|空白、非数字、公式或受保护的内容不会作为 0 计算。点击查看首个位置。|Blank or nonnumeric values, formulas and protected cells aren’t counted as zero. Jump to the first one.|空欄、数値以外、数式、保護されたセルは 0 として扱いません。先頭の位置を表示します。|빈칸, 숫자가 아닌 값, 수식, 보호된 셀은 0으로 계산하지 않아요. 첫 위치를 엽니다.
queryNoDate|表里没有日期列，只能统计当前表，无法确认是哪一天。|No date column. This covers the sheet, not a verified period.|日付列がないため、期間を特定できません。現在の表の集計です。|날짜 열이 없어 날짜를 확인할 수 없어요. 현재 표를 집계했어요.
queryTie|还有数值相同的分组|More groups tie at the cutoff|ほかに同じ値のグループがあります|같은 값인 그룹이 더 있어요
queryGroups|{0} 组|{0} groups|{0} グループ|{0}개 그룹
units|存在不同货币单位，请先按币种拆分。|Mixed currencies. Split the data by currency first.|複数の通貨があります。通貨ごとに分けてください。|통화가 섞여 있어요. 먼저 통화별로 분리하세요.
exactDate|请明确日期列和具体日期，以免错算整张表。|Specify the date column and an exact date to avoid counting the entire sheet.|日付列と具体的な日付を指定してください。|날짜 열과 정확한 날짜를 알려주세요.
noValues|没有可以统计的行。请核对筛选条件、数字和公式。|No usable rows. Check filters, numbers and formulas.|集計対象がありません。条件、数値、数式を確認してください。|집계 가능한 행이 없어요. 조건, 숫자, 수식을 확인하세요.
metricUnits|按销量看|By units|販売数で|판매량순
metricSales|按销售额看|By revenue|売上で|매출순
lookLow|看最低|Lowest first|低い順|낮은 순
lookHigh|看最高|Highest first|高い順|높은 순
showMoreRanks|看前 {0} 名|Top {0}|上位 {0}|상위 {0}개
queryLow|从低到高|Lowest first|低い順|낮은 순
queryHigh|从高到低|Highest first|高い順|높은 순
copyAnswer|复制结果|Copy result|結果をコピー|결과 복사
answerCopied|结果已复制|Result copied|結果をコピーしました|결과를 복사했어요
readAnswer|选中文字后复制|Select the text to copy|文字を選択してコピー|텍스트를 선택해 복사하세요
clearFilter|取消筛选|Clear filter|フィルター解除|필터 해제
filterBlank|为空|is blank|空欄|빈칸
filterPresent|有值|is filled|入力済み|값 있음
dispatchTitle|发货前检查|Before shipping|発送前の確認|발송 전 확인
dispatchNote|表里没有地址列，无法核对收货地址。|No address column. Delivery addresses could not be checked.|住所列がないため、配送先を確認できません。|주소 열이 없어 배송지를 확인할 수 없어요.
dispatchAsk|{0} 行缺{1}，要补多少？|{0} rows lack {1}. What should I use?|{1}が未入力の行が {0} 件あります。いくらにしますか？|{0}개 행에 {1} 값이 없어요. 얼마로 채울까요?
dispatchHelp|只补空白，已有金额和 0 都保留|Fill blanks only. Keep all amounts, including zeros.|空欄だけを補い、0 を含む入力済みの金額は維持します|빈칸만 채워요. 0을 포함한 기존 금액은 유지돼요
dispatchPrompt|可以直接说「运费按六块，顺便清理空格」|Enter an amount or choose an action|金額を入力するか、操作を選択|금액을 입력하거나 작업을 선택하세요
previewFill|填写金额|Set amount|金額を入力|금액 입력
trimNames|清理商品名空格|Trim product names|商品名の空白を削除|상품명 공백 제거
repairPreview|预览改动|Preview changes|変更をプレビュー|변경 미리보기
allFindings|查看明细|Details|詳細|세부 정보
reviewReady|未发现空白或首尾空格|No blanks or outer spaces found|空欄や前後の空白は見つかりませんでした|빈칸이나 앞뒤 공백이 없어요
lookupDone|已补 {0} 格，跳过 {1} 格。|Filled {0} · Skipped {1}|{0} セルを補完、{1} セルをスキップ|{0}개 입력 · {1}개 건너뜀
lookupDemo|试用跨表补全|Try sheet matching|シート照合を試す|시트 대조 체험
lookup|匹配补全|Match and fill|照合して補完|대조해 채우기
lookupIntro|从同一文件的另一张表按编号等信息匹配。只补空白，先预览再确认。|Match by an ID or another shared column in this workbook. Preview before filling empty cells.|同じブックの別シートと番号などを照合します。空欄に入れる内容を先に確認できます。|같은 파일의 다른 시트에서 번호 등으로 대조해요. 빈칸에 넣을 값을 먼저 확인하세요.
lookupSheet|从哪张表查找|Reference sheet|参照するシート|참조 시트
lookupPick|请选择工作表|Choose a sheet|シートを選択|시트 선택
lookupMatch|按哪一列匹配|Match by|照合する列|기준 열
lookupFields|补全哪些列|Fill blanks in|補完する列|채울 열
lookupLimit|一次最多选 8 列。|Select up to 8 columns.|一度に 8 列まで選択できます。|한 번에 최대 8개 열을 선택하세요.
lookupPreview|预览匹配|Preview matches|照合結果を見る|미리 보기
lookupReview|核对补全内容|Review matches|補完内容を確認|채울 내용 확인
lookupPath|从「{0}」按「{1}」匹配到「{2}」|Match {0} to {2} by {1}|「{0}」から「{1}」で「{2}」と照合|‘{0}’에서 ‘{1}’ 기준으로 ‘{2}’에 대조
lookupKept|保留已有内容 {0} 格。只用可见行中的唯一匹配。|Existing values kept · {0}. Unique matches in visible rows only.|入力済みの {0} セルはそのままです。表示行で 1 件だけ一致した値を使います。|입력된 셀 {0}개를 유지해요. 표시된 행에서 하나만 일치하는 값만 사용해요.
lookupCalculated|另有 {0} 格跟随重算。|Recalculated cells · {0}.|ほかに {0} セルが再計算されます。|셀 {0}개도 다시 계산돼요.
lookupFound|待填 {0}|Matched {0}|補完 {0}|일치 {0}
lookupSkipped|已跳过 {0}|Skipped {0}|対象外 {0}|건너뜀 {0}
lookupValue|准备填入|Proposed value|補完する値|채울 값
lookupWhy|跳过原因|Reason|理由|사유
lookupOrigin|来源|Source|参照元|출처
lookupCommit|填入 {0} 格|Fill cells · {0}|{0} セルに入力|셀 {0}개 채우기
lookupKey|缺少可用的匹配值|No usable key|照合する値なし|기준값 없음
lookupMissing|资料表里找不到|No match|一致なし|일치 항목 없음
lookupDuplicate|资料表有多条匹配|Multiple matches|複数一致|여러 항목이 일치
lookupNoValue|来源为空或不可用|Missing or restricted source value|参照先が空欄または制限あり|값이 비었거나 제한됨
lookupLocked|该格不可编辑|Read-only cell|編集不可|읽기 전용 셀
lookupFull|指定列没有可补的空白。|No empty cells in those columns.|指定した列に空欄はありません。|지정한 열에 빈칸이 없어요.
lookupUnavailable|需要同一文件里的两张表，匹配列和待补列须同名且可用。请检查表头与空白。|Choose two sheets in this file with matching headers for the key and the fields to fill. Check for empty cells.|同じファイル内の 2 シートで照合列と補完列の見出しを揃え、空欄を確認してください。|같은 파일의 두 시트에 기준 열과 채울 열의 이름이 같아야 해요. 머리글과 빈칸을 확인하세요.
new|新任务|New task|新しいタスク|새 작업
desktop|桌面上的表格|Desktop spreadsheets|デスクトップの表|바탕 화면의 표
deskKeep|已保留你的指令。选一份表格继续，也可以先改指令。|Your request is ready to edit. Choose a spreadsheet to continue.|指示を確認し、必要に応じて修正してから表を選んでください。|요청을 확인하고 필요한 경우 수정한 다음 표를 선택하세요.
deskNone|没有匹配的文件。请选择下方的桌面表格，或手动打开其他文件。|No exact match. Pick a desktop file or open another file.|一致するファイルがありません。下の一覧から選ぶか、別のファイルを開いてください。|일치하는 파일이 없어요. 목록에서 선택하거나 다른 파일을 여세요.
noDesktopFiles|桌面上没找到可用的本地表格。请手动选择文件。|No local spreadsheets were found on the desktop. Open a file instead.|デスクトップにローカルの表が見つかりません。ファイルを選んでください。|바탕 화면에 로컬 표가 없어요. 파일을 직접 선택하세요.
deskPick|只列出本机桌面上的表格，点击文件名才会读取。|Local desktop files only. Nothing is read until you choose a file.|デスクトップ上のローカルの表だけを表示します。名前を選ぶと読み込みます。|바탕 화면의 로컬 표만 표시합니다. 이름을 눌러야 내용을 읽습니다.
deskApply|选定文件后在本地草稿中执行|Apply to a local draft after choosing a file|選択後にローカルの下書きで実行|파일 선택 후 로컬 초안에 적용
deskTask|要继续的指令|Continue with|続ける指示|이어서 할 작업
deskHelp|可先说「打开桌面上的订单，检查表格」，再确认文件。也可以在 Excel 单选一格，读取后说「把这一格改成 5」。|Try “Open desktop Orders, check table”, then confirm the file. For Windows Excel, select one cell, import the workbook and say “Set this cell to 5”.|「デスクトップの注文を開いて、表を確認」と入力し、ファイルを選びます。Windows の Excel では読み込み前にセルを選び「このセルを5に変更」と言えます。|“바탕 화면의 주문을 열고 표 검사”를 입력하고 파일을 선택하세요. Windows Excel에서는 한 셀을 선택하고 불러온 뒤 “이 셀을 5로 변경”이라고 말해 보세요.
open|选择表格|Open file|ファイルを開く|파일 열기
paste|粘贴数据|Paste data|表を貼り付け|데이터 붙여넣기
pasteLabel|粘贴带表头的内容|Paste a table with headers|見出しを含む表を貼り付け|머리글이 포함된 표 붙여넣기
pasteHint|从 Excel 或 WPS 复制后，在这里粘贴。|Paste cells copied from a spreadsheet.|表計算ソフトからコピーしたセルを貼り付けてください。|스프레드시트에서 복사한 셀을 여기에 붙여넣으세요.
load|载入表格|Load table|読み込む|표 불러오기
demo|试用示例订单|Try sample orders|注文サンプルを試す|주문 예시 체험
sample|示例订单|Sample orders|注文サンプル|주문 예시
pasted|粘贴的表格|Pasted table|貼り付けた表|붙여넣은 표
dropNow|松开载入文件|Release to open|離して開く|놓아서 열기
local|本机处理|On device|この端末|기기에서 처리
online|使用模型|Use AI|AI を使う|AI 사용
onlineName|AI 规划|AI planner|AI プラン|AI 계획
command|输入任务|Describe a task|操作を入力|작업 입력
readyText|输入下一步，或点上方的建议|Type the next step or choose a suggestion|次の操作を入力するか、候補を選んでください|다음 작업을 입력하거나 위의 제안을 선택하세요
offlineText|输入下一步，例如把 B2 改成 20|Try changing B2 to 20 with B2 = 20|次の操作を入力　例　B2 = 20|다음 작업을 입력하세요. 예시 B2 = 20
draftHint|仅修改草稿|Draft only|下書きのみ|초안만 수정
editHint|转写后可编辑|Edit before sending|送信前に編集可|보내기 전에 수정 가능
actions|操作|Actions|操作|작업
pin|窗口置顶|Keep on top|最前面に固定|항상 위에
unpin|取消置顶|Unpin window|固定を解除|고정 해제
more|更多选项|More options|その他|더 보기
undo|撤销|Undo|元に戻す|실행 취소
redo|重做|Redo|やり直す|다시 실행
copy|另存副本|Save a copy|コピーを保存|사본 저장
copyLinked|另存含公式副本|Save a copy with formulas|数式付きで保存|수식 포함 저장
formulaHint|默认将计算结果存为数值。只有四则运算或运费规则时，可从保存菜单另存含公式副本，回到 Excel 后继续联动。|New calculations are saved as values. For arithmetic and shipping rules, choose Save a copy with formulas to keep them live in Excel.|新しい計算結果は通常は値で保存します。四則演算と送料計算のみの場合、保存メニューの「数式付きで保存」で Excel でも再計算できます。|새 계산 결과는 기본적으로 값으로 저장됩니다. 사칙연산과 배송비 규칙만 있다면 ‘수식 포함 저장’으로 Excel에서도 자동으로 계산할 수 있어요.
formulaInput|公式副本需要纯数字输入，且只支持四则运算和运费规则。可改存数值副本。|Formula copies require numeric inputs and support only arithmetic and shipping rules. Save values instead.|数式付きの保存には数値入力が必要で、四則演算と送料計算のみ対応します。値として保存できます。|수식 사본은 숫자 입력과 사칙연산 및 배송비 규칙만 지원합니다. 값으로 저장할 수 있어요.
manualCalc|此工作簿使用手动计算，可另存数值副本。|This workbook uses manual calculation. Save a copy with values.|このブックは手動計算のため、値として保存できます。|수동 계산 통합 문서입니다. 값으로 저장해 주세요.
saveMenu|其他保存方式|Save options|保存オプション|저장 옵션
replace|备份并写回原表|Back up and replace original|バックアップして上書き|백업 후 원본에 반영
review|查看改动|Review changes|変更を確認|변경 내용 보기
diff|{0} 处改动|{0} changes|変更 {0} 件|변경 {0}개
diffOne|1 处改动|1 change|変更 1 件|변경 1개
diffOn|只看改动|Changed rows only|変更行のみ|변경된 행만
all|显示全部|Show all|すべて表示|전체 보기
grid|表格草稿|Spreadsheet draft|表の下書き|스프레드시트 초안
noRows|没有可显示的数据行。请检查表头。|No rows to show. Check the header row.|表示するデータがありません。見出し行を確認してください。|표시할 데이터가 없습니다. 머리글 행을 확인하세요.
prev|上一页|Previous page|前のページ|이전 페이지
next|下一页|Next page|次のページ|다음 페이지
rows|{0} 行|{0} rows|{0} 行|{0}행
row|第 {0} 行|Row {0}|{0} 行目|{0}행
firstRows|选中列名所在的行。轻划只处理下方的数据。|Choose the row with column names. Only the data below it will be edited.|列名の行を選択してください。その下のデータだけを編集します。|열 이름이 있는 행을 선택하세요. 그 아래의 데이터만 편집합니다.
header|选择表头行|Choose header row|見出し行を選択|머리글 행 선택
chooseSheet|切换工作表|Switch sheet|シートを切り替える|시트 전환
before|原值|Original|変更前|원래 값
after|新值|New|変更後|새 값
emptyCell|空白|Blank|空白|빈칸
cachedHint|原有公式显示上次保存的值，请在 Excel 里重算。|Existing formulas show saved values. Recalculate them in Excel.|既存の数式は保存時の値を表示します。Excel で再計算してください。|기존 수식은 저장된 값을 표시합니다. Excel에서 다시 계산하세요.
computedCell|随来源列重算|Recalculated from source columns|元の列から再計算|원본 열에 따라 다시 계산
applicable|载入成功，尚未改动原表|Loaded. Original unchanged.|読み込みました。元の表は変更されていません。|표를 불러왔어요. 원본은 그대로입니다.
enter|回车预览|Enter to preview|Enter でプレビュー|Enter로 미리 보기
send|预览操作|Preview task|操作をプレビュー|작업 미리 보기
dictation|中文听写|Chinese dictation|中国語音声入力|중국어 받아쓰기
dictationLight|中文 · 轻量|Chinese · Light|中国語 · 軽量|중국어 · 경량
dictationMulti|中文 · 经典|Chinese · Classic|中国語 · 従来版|중국어 · 기본형
dictationModel|离线识别 · {0}|On device · {0}|端末内で認識 · {0}|기기에서 인식 · {0}
mic|按住说话，或单击开始与结束|Hold to talk or click to start and stop|長押しで話す、またはクリックで開始・終了|길게 눌러 말하거나 클릭해서 시작 및 완료
starting|正在打开麦克风…|Starting microphone…|マイクを起動中…|마이크를 여는 중…
listening|正在听|Listening|録音中|듣는 중
decoding|本机转写中…|Transcribing locally…|端末で文字起こし中…|기기에서 음성을 변환하는 중…
voiceReview|已转写，确认后按回车|Check the transcript, then press Enter|内容を確認して Enter|내용을 확인한 후 Enter를 누르세요
finish|结束录音|Finish recording|録音を終了|녹음 완료
dismiss|关闭|Close|閉じる|닫기
cancel|取消|Cancel|キャンセル|취소
stop|停止|Stop|停止|중지
working|正在处理…|Working…|処理中…|처리 중…
done|完成|Done|完了|완료
saved|已保存副本「{0}」|Copy saved as “{0}”|「{0}」にコピーを保存しました|사본 “{0}” 저장 완료
backed|已写回，备份为「{0}」|Original updated. Backup “{0}”|上書きしました。バックアップ「{0}」|원본에 반영했어요. 백업 “{0}”
show|打开文件夹|Show folder|フォルダを開く|폴더 열기
language|界面语言|Language|表示言語|표시 언어
guide|使用帮助|Quick guide|使い方|사용 방법
close|关闭这份表格|Close spreadsheet|この表を閉じる|이 표 닫기
tryTools|试用扩展|Try extensions|拡張を試す|확장 기능 체험
sampleTools|适用于示例订单，点开可查看步骤|Review an example for the sample orders|サンプル注文用の手順を確認できます|샘플 주문용 확장 기능을 눌러 단계를 확인하세요
operateLocal|在本机运行|Run on this device|端末で実行|이 기기에서 실행
extensions|本地扩展|Local extensions|ローカル拡張|로컬 확장
addExt|载入扩展|Load extension|拡張を読み込む|확장 불러오기
remove|移除|Remove|削除|제거
aboutExt|可以载入 .snapling-action 计算插件或带轻划操作的 SKILL.md。仅本窗口生效。|Load a .snapling-action calculation or a SKILL.md with Snapling steps. It stays in this window only.|.snapling-action または軽量な操作を含む SKILL.md を読み込めます。このウィンドウでのみ有効です。|.snapling-action 또는 Snapling 작업이 포함된 SKILL.md를 이 창에서만 불러옵니다.
reviewExt|确认载入扩展|Review extension|拡張を確認|확장 확인
wasm|受限计算|Sandboxed calculation|制限付き計算|제한된 계산
skill|本地步骤|Local recipe|ローカル手順|로컬 작업 순서
extNote|只能在草稿上运行指定操作，没有文件和网络权限。|Only the listed draft operations are allowed. No file or network access.|下書き上の指定された操作のみ実行可能。ファイルとネットワークへのアクセスはありません。|초안에서 지정된 작업만 실행할 수 있습니다. 파일 및 네트워크 접근 권한은 없습니다.
added|已载入，可从「操作」中使用|Loaded. Open Actions to use it.|読み込みました。「操作」から使用できます。|불러왔어요. 작업 메뉴에서 사용하세요.
share|发送给模型前确认|Review before sending|送信前の確認|모델에 전송하기 전 확인
shareNote|以下内容会发给所选模型，可能消耗额度。不会附带其他行、音频或文件路径。|Only the following data and a fixed instruction go to the selected model. Usage may cost money. No other rows, audio or file paths.|以下の内容と固定の指示のみを選択したモデルに送信します。料金が発生する場合があります。他の行、音声、ファイルパスは送りません。|아래 정보와 고정 지시문만 선택한 모델로 보냅니다. 비용이 발생할 수 있습니다. 다른 행, 음성, 파일 경로는 전송하지 않습니다.
sendOnce|仅发送这一次|Send once|今回のみ送信|이번만 전송
onlineHint|发送前会确认|Confirm before sending|送信前に確認|전송 전 확인
help1|拖入表格，或在 Excel、WPS 里复制数据后粘贴。轻划读取磁盘上已保存的版本。|Drop a file or paste cells copied from your spreadsheet. Opening a file reads its saved version.|表をドロップするか、コピーしたセルを貼り付けます。ファイルは保存済みの内容を読み込みます。|파일을 놓거나 복사한 셀을 붙여넣으세요. 파일은 저장된 버전으로 열립니다.
help2|单击单元格直接输入，按回车确认。点表格左上角可改表头行。浅绿色表示已改动，点改动数量可筛选。|Select a cell and type. Enter confirms. Choose the header in the top left. Mint cells have changed. Filter with the change count.|セルを選び、入力後 Enter で確定。表の左上から見出し行を変更できます。薄緑は変更箇所です。変更件数で絞り込めます。|셀을 선택해 입력하고 Enter로 확인하세요. 왼쪽 위에서 머리글을 설정하고 변경 개수를 눌러 연녹색 셀을 찾을 수 있어요.
help3|本机支持清理、补空白、标记重复、替换和列计算。语音只转成可编辑文字。现有公式不会在轻划中执行。|Local commands trim, fill blanks, flag duplicates, replace text and calculate columns. Speech produces editable text. Existing formulas are never executed here.|端末上で空白除去、空欄補完、重複確認、置換、列計算ができます。音声は編集可能な文字になります。元の数式は実行しません。|공백 정리, 빈칸 채우기, 중복 표시, 바꾸기, 열 계산을 지원합니다. 음성은 수정 가능한 텍스트로 바뀝니다. 기존 수식은 실행하지 않습니다.
sampleCommands|清理首尾空格；把空白运费填成 8\n实付 = 单价 × 数量 + 运费\n运费 6 元，满 100 包邮|Trim spaces; Fill blank Shipping with 8\nTotal = Price * Qty + Shipping\nShipping 6, free from 100|前後の空白を削除、送料の空欄を8で埋める\n支払額 = 単価 × 数量 + 送料\n送料6、100以上で無料|앞뒤 공백 제거; 배송비 빈칸을 8로 채우기\n결제액 = 단가 × 수량 + 배송비\n배송비 6, 100 이상 무료
voiceSave|还可以说「撤销」「查看改动」或「保存副本」。保存时由你选择文件位置。|Try “Undo”, “Show changes” or “Save a copy”. You always choose the destination.|「元に戻す」「変更を確認」「コピーを保存」も使えます。保存先は自分で選択します。|“실행 취소”, “변경 내용 보기”, “사본 저장”도 가능합니다. 저장 위치는 직접 선택하세요.
shortcuts|打开　Ctrl + O　　保存副本　Ctrl + S\n麦克风　Alt + M　　停止　Esc|Open　Ctrl + O　　Save copy　Ctrl + S\nMicrophone　Alt + M　　Cancel　Esc|開く　Ctrl + O　　コピーを保存　Ctrl + S\nマイク　Alt + M　　中止　Esc|열기　Ctrl + O　　사본 저장　Ctrl + S\n마이크　Alt + M　　중지　Esc
trim|清理首尾空格|Trim whitespace|前後の空白を削除|앞뒤 공백 제거
fill|填补空白|Fill blanks|空欄を埋める|빈칸 채우기
addColumn|新增一列|Add a column|列を追加|열 추가
existing|已有同名列，请换一个列名。|That column exists. Use a different name.|同じ列名があります。別の名前にしてください。|같은 이름의 열이 있어요. 다른 이름을 사용하세요.
noMatch|找不到完全匹配的可见行，请核对内容和大小写。|No visible row matches exactly. Check spelling and case.|表示中の行に完全一致がありません。大文字小文字も確認してください。|일치하는 표시 행이 없어요. 대소문자를 확인하세요.
multipleMatches|有多行符合条件，未修改。请用唯一编号或指定行号。|More than one row matches. Use a unique ID or a row number.|複数行が該当するため変更しません。固有の ID か行番号で指定してください。|일치하는 행이 여럿이라 변경하지 않았어요. 고유 ID 또는 행 번호로 지정하세요.
question|「{0}」有 {1} 处空白，填多少再继续？|What value should fill the {1} blanks in {0}?|「{0}」の空欄 {1} 件に入れる数値は？|‘{0}’ 열의 빈칸 {1}개를 어떤 숫자로 채울까요?
questionSingle|「{0}」有 1 处空白，填多少再继续？|What value should fill the blank in {0}?|「{0}」の空欄 1 件に入れる数値は？|‘{0}’ 열의 빈칸을 어떤 숫자로 채울까요?
questionHint|输入或说出一个数字|Type or say a number|数値を入力するか話してください|숫자를 입력하거나 말하세요
resumeHint|补空白并继续|Fill and continue|補完して続行|채우고 계속
replyNumber|请给出一个明确的数字，或取消后手动修改。|Enter one number, or cancel to edit manually.|数値を 1 つ指定するか、キャンセルして手動で編集してください。|숫자 하나만 입력하거나 취소 후 직접 편집하세요.
assign|设置整列|Set column|列を設定|열 값 설정
set|编辑单元格|Edit a cell|セルを編集|셀 수정
substitute|替换文字|Replace text|文字を置換|텍스트 바꾸기
calculate|计算新列|Calculate column|列を計算|열 계산
shipping|满额包邮|Free shipping threshold|送料無料の条件|무료 배송 기준
duplicates|标记重复|Flag duplicates|重複を確認|중복 표시
extension|计算插件|Calculation plugin|計算プラグイン|계산 플러그인
chooseColumn|选择列|Choose column|列を選択|열 선택
allColumns|所有可编辑列|All editable columns|編集可能な列すべて|편집 가능한 모든 열
targetColumn|结果列名|Result column|結果の列名|결과 열 이름
sourceColumn|要检查的列|Column to check|確認する列|확인할 열
value|要填写的值|Value|入力する値|입력할 값
from|查找内容|Find|検索する文字|찾을 내용
to|替换为|Replace with|置換後|바꿀 내용
expression|计算方式|Expression|計算式|계산식
mathNote|点列名插入。支持加减乘除、百分比和括号，结果保留两位小数。|Choose a column to insert it. Use + − × ÷, percentages and parentheses. Results round to two decimals.|列名をクリックして挿入。四則演算、百分率、括弧を利用できます。結果は小数第 2 位に丸めます。|열 이름을 눌러 추가하세요. 사칙연산, 백분율과 괄호를 지원하며 소수 둘째 자리까지 반올림합니다.
preview|预览改动|Preview changes|変更をプレビュー|변경 미리 보기
dupLabel|重复|Duplicate|重複|중복
dupCol|查重|Check|確認|확인
calcCol|计算结果|Result|計算結果|계산 결과
editFirst|先按回车确认编辑，或按 Esc 取消。|Press Enter to finish editing, or Esc to cancel.|Enter で編集を確定するか、Esc で取り消してください。|Enter로 편집을 마치거나 Esc로 취소하세요.
multiline|此单元格含换行，请在原表中编辑，避免丢失内容。|Edit multi-line cells in the original to preserve line breaks.|改行を保持するため元の表で編集してください。|줄바꿈이 있는 셀은 원본에서 편집하세요.
encoding|选择文件编码|Choose file encoding|文字コードを選択|인코딩 선택
encodingHelp|文件使用了其他编码。请核对预览中的文字和数字，再载入。|Review the text and numbers before opening this non-UTF-8 file.|UTF-8 以外のファイルです。文字と数値を確認してから開いてください。|UTF-8 이외의 파일입니다. 문자와 숫자를 확인한 뒤 여세요.
excel|从 Excel 读取|From Excel|Excel から|Excel에서 읽기
fromExcel|选择已打开的工作簿|Choose an open workbook|開いているブックを選択|열린 통합 문서 선택
excelNote|读取所选本地 XLSX 的已保存版本，定位到当前工作表。编辑后另存为副本。|Reads the saved local XLSX and selects its active sheet. Edits are saved as a copy.|ローカル XLSX の保存済みの内容を読み、現在のシートを表示します。変更はコピーに保存します。|저장된 로컬 XLSX에서 현재 시트를 엽니다. 편집은 사본에 저장됩니다.
excelSnapshot|来自 Excel · 已保存的快照，只能另存副本|Excel snapshot · Save as a copy|Excel の保存済みデータ・コピーに保存|Excel에 저장된 내용 · 사본으로 저장
excelNone|未找到打开的 Excel 工作簿。也可以拖入文件或粘贴选区。|No open Excel workbook found. Drop a file or paste cells instead.|Excel のブックが見つかりません。ファイルをドロップするか、表を貼り付けてください。|열린 Excel 통합 문서가 없습니다. 파일을 끌어 놓거나 셀을 붙여 넣으세요.
excelUnsaved|Excel 中还有未保存的改动。请先保存，或直接粘贴选区。|Save pending edits in Excel first, or paste the selected cells.|Excel に未保存の変更があります。保存するか、セルを貼り付けてください。|Excel에 저장되지 않은 변경 사항이 있습니다. 먼저 저장하거나 셀을 붙여 넣으세요.
excelBusy|窗口已切换或 Excel 正忙，请结束编辑后重新选择。|Excel is busy or the window changed. Finish editing and choose again.|Excel が使用中か、ウィンドウが変わりました。編集を終え、選び直してください。|Excel이 사용 중이거나 창이 바뀌었습니다. 편집을 마치고 다시 선택하세요.
excelLocal|仅支持已保存的本地 XLSX。云端表格可以复制选区后粘贴。|Select a saved local XLSX. For cloud files, copy and paste cells.|保存済みのローカル XLSX を選択してください。クラウドの場合はセルを貼り付けてください。|저장된 로컬 XLSX를 선택하세요. 클라우드 파일은 셀을 복사해 붙여 넣으세요.
mcp|本机 MCP|Local MCP|ローカル MCP|로컬 MCP
mcpPrompt|连接本机服务|Use a local service|ローカルサービスを使う|로컬 서비스 사용
mcpDescription|仅支持提供 snapling_sheet_plan 的本机服务。填写已有服务的端口，本次窗口有效。发送前会再次确认。|Requires a local service with snapling_sheet_plan. Set its port for this window. Each request needs your approval.|snapling_sheet_plan を提供するローカルサービスのポートを入力します。このウィンドウのみ有効で、送信ごとに確認します。|snapling_sheet_plan을 제공하는 로컬 서비스의 포트를 입력하세요. 현재 창에만 적용되며 매번 전송을 확인합니다.
mcpPortLabel|本机端口|Local port|ポート|포트
mcpPort|请输入 1024 到 65535 之间的端口号。|Enter a port from 1024 to 65535.|1024～65535 のポートを指定してください。|1024~65535 사이의 포트를 입력하세요.
mcpShare|确认调用本机服务|Approve local service call|ローカル呼び出しの確認|로컬 호출 확인
mcpNote|会把下列数据交给该服务的 snapling_sheet_plan。服务能自行联网，请确认你信任它。不会附带其他行、音频、密钥或文件路径。|These fields go to snapling_sheet_plan. Only use a trusted service. It can access the network independently. No additional rows, audio, keys or paths are attached.|下記の情報を snapling_sheet_plan に渡します。外部通信できるため、信頼するサービスのみご利用ください。他の行、音声、キー、パスは添付しません。|아래 정보를 snapling_sheet_plan에 전달합니다. 자체적으로 네트워크에 접근할 수 있으므로 신뢰하는 서비스만 이용하세요. 다른 행, 음성, 키, 파일 경로는 포함하지 않습니다.
mcpFailed|本机服务没有响应，请检查端口和服务状态。|Check the local service and its port.|サービスとポートを確認してください。|로컬 서비스와 포트를 확인하세요.
mcpProtocol|服务未提供兼容的表格操作，草稿未改动。|No compatible spreadsheet plan. Draft unchanged.|互換性のある操作がありません。下書きは変更されていません。|호환되는 작업을 받지 못했습니다. 초안은 그대로입니다.
sentFields|查看完整发送内容|View exact task data|送信データの詳細|전체 전송 데이터 보기
inspect|检查表格|Check table|表を確認|표 검사
aggregate|汇总一列|Column summary|列を集計|열 요약
statsTitle|{0} · 汇总|{0} · Summary|{0} の集計|{0} 요약
inspectTitle|已检查 {0} 行|Checked {0} rows|{0} 行を確認|{0}개 행 검사 완료
clean|可编辑区域没有发现空白或首尾空格。|No blanks or outer spaces in the editable area.|編集可能な範囲に空欄や前後の空白はありません。|편집 가능한 영역에 빈칸이나 앞뒤 공백이 없습니다.
blanks|空白 {0} 处|{0} blank|空欄 {0} 件|빈칸 {0}개
edges|首尾空格 {0} 处|{0} with outer spaces|前後に空白 {0} 件|앞뒤 공백 {0}개
skipped|跳过 {0} 个只读单元格|{0} read-only skipped|読み取り専用 {0} 件を除外|읽기 전용 {0}개 제외
nonNumbers|非数字 {0} 处|{0} non-numeric|数値以外 {0} 件|숫자가 아닌 셀 {0}개
numericRows|计入 {0} 个数值|{0} values included|対象の数値 {0} 件|숫자 {0}개 포함
statsNote|只统计可见、可读取的数值。不同币种不会自动换算。|Visible, readable numbers only. No currency conversion.|表示中の読み取り可能な数値のみ集計します。通貨の換算は行いません。|표시된 읽을 수 있는 숫자만 포함하며 통화 변환은 하지 않습니다.
sum|合计|Sum|合計|합계
average|平均值|Average|平均|평균
min|最小值|Minimum|最小|최소
max|最大值|Maximum|最大|최대
chooseCell|请先点一下要修改的单元格。|Select the cell to change first.|編集するセルを選択してください。|변경할 셀을 먼저 선택하세요.
context|无法确定要改哪一步，请指明列名或单元格。|Specify the column or cell to correct.|変更する列またはセルを指定してください。|수정할 열이나 셀을 지정하세요.
unknownSheet|请使用完整的工作表名称。|Use the exact sheet name.|シート名を正確に指定してください。|정확한 시트 이름을 입력하세요.
corrected|已更正|Corrected|修正済み|수정 완료
location|位置|Cell|セル|셀
earlier|前几次操作|Earlier edits|これまでの操作|이전 작업
goTo|定位到 {0}|Go to {0}|{0} へ移動|{0} 셀로 이동
affected|当前工作表|Current sheet|現在のシート|현재 시트
recalc|已自动重算|Recalculated|再計算しました|자동으로 다시 계산됨
steps|本次操作|Latest edits|今回の操作|최근 작업
rules|联动列|Linked columns|連動する列|연동된 열
changedHint|浅绿色为改动，单击可编辑|Mint marks changes. Click to edit.|薄緑は変更箇所です。クリックして編集。|연녹색 셀은 변경된 값입니다. 클릭해서 수정하세요
stepHelp|在草稿内随输入重算，导出为数值。|Recalculates in this draft and exports as values.|下書き内で再計算し、値として保存します。|초안에서 다시 계산하며 값으로 저장합니다.
hidden|未显示隐藏行或列，批量处理会跳过它们。|Hidden rows or columns are omitted and skipped.|非表示の行や列は処理の対象外です。|숨긴 행과 열은 건너뜁니다.
active|已在草稿完成|Applied to draft|下書きに反映しました|초안에 적용됨
invalid|这项操作暂时不可用，请检查输入。|Check the input and try again.|入力内容を確認してやり直してください。|입력 내용을 확인하고 다시 시도하세요.
format|请选择 XLSX、UTF-8 CSV 或 TSV 表格。|Choose XLSX, UTF-8 CSV or TSV.|XLSX、UTF-8 の CSV または TSV を選んでください。|XLSX, UTF-8 CSV 또는 TSV를 선택하세요.
read|文件无法读取，请检查路径和访问权限。|Check the file location and access permissions.|ファイルの場所とアクセス権を確認してください。|파일 위치와 접근 권한을 확인하세요.
workbook|无法读取工作簿，请检查格式或另存为普通 XLSX。|Check the file or save it as a standard XLSX.|通常の XLSX として保存し直してください。|일반 XLSX 파일로 다시 저장하세요.
empty|缺少数据行，请检查表头。|No data rows. Check the header.|データ行がありません。見出しを確認してください。|데이터 행이 없습니다. 머리글을 확인하세요.
noBook|先打开表格或载入示例。|Open a file or the sample first.|ファイルまたはサンプルを開いてください。|파일 또는 예시를 먼저 여세요.
tooBig|超出处理上限，请拆分表格或缩短输入。|Split the table or shorten the input.|表を分割するか、入力を短くしてください。|표를 나누거나 입력을 줄이세요.
save|保存失败，请检查文件夹权限或另选位置。|Check write permissions or choose another folder.|書き込み権限を確認するか、別の場所を選んでください。|쓰기 권한을 확인하거나 다른 폴더를 선택하세요.
exists|文件已存在，请换个名称保存副本。|File exists. Use a new name for the copy.|同名のファイルがあります。別の名前を付けてください。|파일이 이미 있습니다. 사본 이름을 변경하세요.
verify|输出复查未通过，请保留原表并检查数据。|Verification failed. Keep the original and review the data.|出力の確認に失敗しました。原本を保管して内容を確認してください。|검증에 실패했습니다. 원본을 보관하고 데이터를 확인하세요.
conflict|原文件已在别处更改，请另存副本或重新打开。|The source has changed. Save a copy or reopen it.|元のファイルが変更されました。別名で保存するか開き直してください。|원본이 변경되었습니다. 사본을 저장하거나 다시 여세요.
busyFile|文件可能被占用或只读，请关闭文件后重试或另存副本。|Close the open file or save a copy. The original may be locked.|元のファイルを閉じるか、コピーを保存してください。|열려 있는 파일을 닫거나 사본을 저장하세요.
unsafeBook|工作簿包含外部数据、嵌入对象或不支持的内容。请复制需要的单元格。|This workbook has external or unsupported content. Paste the cells you need.|外部データや未対応の内容があります。必要なセルを貼り付けてください。|외부 또는 지원하지 않는 콘텐츠가 있습니다. 필요한 셀만 붙여넣으세요.
dirty|已有改动，撤销后再切换表头。|Undo edits before changing the header.|見出し行を変える前に変更を取り消してください。|변경 사항을 취소한 후 머리글을 바꾸세요.
column|找不到对应的列，请核对列名或改用 @A 这样的列号。|Check the column name or use a reference such as @A.|列名を確認するか @A のような列番号を使用してください。|열 이름을 확인하거나 @A처럼 열 번호를 사용하세요.
ambiguous|有同名列，请用 @A 这样的列号。|Duplicate headers. Refer to columns as @A, @B, etc.|同じ見出しが複数あります。@A などで指定してください。|열 이름이 중복됩니다. @A처럼 지정하세요.
rowError|这行不可编辑，请确认行号和表头。|Check the row number and header.|行番号と見出しを確認してください。|행 번호와 머리글을 확인하세요.
locked|已保护公式、日期、合并单元格或只读区域。请换一列。|Formula, date, merged or protected cell. Choose another column.|数式、日付、結合、保護セルです。別の列を選んでください。|수식, 날짜, 병합 또는 보호된 셀입니다. 다른 열을 선택하세요.
computed|这一列会自动计算，请修改来源列或计算方式。|Edit the source or calculation for this linked column.|元の列または計算式を変更してください。|연동된 열입니다. 원본 열이나 계산식을 수정하세요.
cycle|计算会形成循环引用，请换一个结果列。|Circular dependency. Choose another result column.|循環参照です。別の結果列を選択してください。|순환 참조입니다. 다른 결과 열을 선택하세요.
missingValue|缺少参与计算的值，请先补空白。|Fill blank inputs before calculating.|空欄を埋めてから計算してください。|계산하기 전에 빈칸을 채우세요.
number|数值或精度超出范围，请核对数据。|Check the number and its precision.|数値と桁数を確認してください。|숫자와 자릿수를 확인하세요.
mathError|请检查计算方式，只支持列名、数字和四则运算。|Check the expression. Use headers, numbers and arithmetic.|式を確認してください。列名、数値、四則演算が使えます。|계산식을 확인하세요. 열 이름, 숫자 및 사칙연산을 사용할 수 있습니다.
zero|除数为零，请检查数据。|Cannot divide by zero.|ゼロで割ることはできません。|0으로 나눌 수 없습니다.
tooMany|请把任务拆成更少的步骤。|Use fewer steps in this task.|操作を少ない手順に分けてください。|작업을 더 적은 단계로 나누세요.
unknown|本机没读懂这句。可选「操作」或交给模型理解。|Local rules could not match this. Choose Actions or use AI.|端末で認識できません。「操作」または AI を使ってください。|기기에서 이해하지 못했어요. 작업 메뉴나 AI를 사용하세요.
unchanged|已经符合要求，没有新改动。|Already matches. Nothing changed.|すでに条件を満たしており、変更はありません。|이미 조건에 맞습니다. 변경된 내용이 없습니다.
history|没有可恢复的操作。|No more changes to restore.|これ以上戻せません。|복원할 작업이 없습니다.
stale|表格或配置已经变化，请重新确认。|The sheet or settings changed. Review and try again.|表または設定が変わりました。もう一度確認してください。|표 또는 설정이 변경되었습니다. 다시 확인하세요.
cancelled|已取消|Cancelled|キャンセルしました|취소됨
busy|当前操作结束后再试。|Try again when the current task finishes.|処理が終わってからお試しください。|현재 작업이 끝나면 다시 시도하세요.
oneFile|每次只打开一个文件。|Open one file at a time.|一度に 1 ファイルずつ開いてください。|한 번에 한 파일만 여세요.
noModel|请先在轻划的模型设置中选择服务。|Choose a provider in Snapling model settings first.|Snapling のモデル設定でサービスを選択してください。|먼저 Snapling 모델 설정에서 서비스를 선택하세요.
modelFailed|模型请求失败，请检查网络和模型设置。|Check your network and model settings.|ネットワークとモデル設定を確認してください。|네트워크와 모델 설정을 확인하세요.
modelKey|无法读取所选模型的密钥，请检查轻划设置。|Check the saved key in Snapling settings.|Snapling の設定で保存したキーを確認してください。|Snapling 설정에서 저장한 키를 확인하세요.
headers|表头过长或含特殊字符，请缩短或改用本机操作。|Check column headers or use local actions.|列見出しを確認するか、端末の操作を使ってください。|머리글을 확인하거나 기기 작업을 사용하세요.
modelOutput|模型未返回支持的操作，草稿未更改。|Unsupported model response. Draft unchanged.|モデルの操作が未対応です。下書きは変更されていません。|지원하지 않는 모델 응답입니다. 초안은 변경되지 않았어요.
pluginFormat|不是支持的计算插件或轻划技能。|Unsupported action plugin or skill.|未対応の計算プラグインまたはスキルです。|지원하지 않는 계산 플러그인 또는 스킬입니다.
pluginMissing|请先载入对应的扩展。|Load the required extension first.|先に必要な拡張を読み込んでください。|필요한 확장을 먼저 불러오세요.
pluginDuplicate|扩展已存在或达到窗口上限。|This extension is loaded or the session is full.|読み込み済み、または拡張数の上限です。|확장이 이미 존재하거나 한도에 도달했습니다.
pluginTrap|计算越界或超时，已停止插件。|The plugin hit its limits and was stopped.|実行制限に達したためプラグインを停止しました。|계산 한도를 초과해 플러그인을 중지했어요.
pluginUsed|当前表格或历史记录仍需要这个扩展。|The table or undo history still needs this extension.|この拡張は表または履歴で使用中です。|표 또는 실행 취소 기록에서 이 확장을 사용 중입니다.
speechModel|未找到完整的本地语音组件，可继续打字。|Local speech files are unavailable. You can still type.|音声コンポーネントがありません。文字入力は使用できます。|로컬 음성 구성 요소가 없습니다. 텍스트 입력은 가능합니다.
microphone|麦克风录音失败，请重试|Microphone failed. Try again.|録音できません。再試行してください|녹음하지 못했습니다. 다시 시도하세요
micDenied|请在系统设置中允许麦克风访问|Allow microphone access in system settings.|システム設定でマイクを許可してください|시스템 설정에서 마이크 접근을 허용하세요
micBusy|麦克风正被占用，请关闭其他录音应用后重试|Microphone busy. Close other recording apps and retry.|マイクを使用中のアプリを閉じて再試行してください|마이크를 사용하는 앱을 닫고 다시 시도하세요
micUnavailable|麦克风不可用，请检查系统默认输入设备|Check the default microphone in system settings.|既定の入力機器を確認してください|기본 입력 장치를 확인하세요
micFormat|不支持当前录音格式，请更改系统输入格式|Change the microphone format in system settings.|システム設定でマイクの形式を変更してください|시스템 설정에서 마이크 형식을 변경하세요
micStalled|未收到音频数据，请重新连接麦克风|No audio data. Reconnect your microphone.|音声データが届きません。マイクを再接続してください|오디오 데이터가 없습니다. 마이크를 다시 연결하세요
silence|没有听清，请再试一次。|No clear speech. Try again.|聞き取れませんでした。もう一度お試しください。|잘 들리지 않았습니다. 다시 시도하세요.
speechInput|语音无法识别，可重试或打字。|Could not transcribe. Try again or type.|文字起こしできません。再試行するか入力してください。|음성을 인식하지 못했습니다. 다시 시도하거나 입력하세요.
speechTimeout|语音识别超时，请缩短录音。|Try a shorter recording.|録音時間を短くしてください。|더 짧게 녹음해 보세요.
`
  .trim()
  .split('\n')
  .reduce((out, s) => {
    const [k, ...v] = s.split('|');
    if (!k || out[k] || v.length !== 4) throw Error('locale ' + k);
    out[k] = v.map((s) => s.replaceAll('\\n', '\n'));
    return out;
  }, Object.create(null));
let lang = 0;
const t = (k, ...args) =>
  (labels[k] || labels.invalid)[lang].replace(/\{(\d+)\}/g, (_, i) => args[i] ?? '');
const message = (code) => t({ row: 'rowError', expression: 'mathError', steps: 'tooMany' }[code] || code);
