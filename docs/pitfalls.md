# 踩坑记录（1–136）

> 从 `AGENTS.md` §18 拆出。编号是稳定标识，正文里的「踩坑 94」等都指这里，**不要重排**。
> 多数条目录于单体时期（`model/store/service/handler` 分层），但绝大多数教训与架构无关
> （sea-orm / axum / 错误处理 / 归一化 / 前端），重写后依然成立。
> 少数只针对旧结构的条目（如 `store/` 分组规则、`TokenKind`）遇到时以
> `AGENTS.md` §11「表归属」/ §14「错误分层」为准。
>
> 术语（S3 / gRPC / TTL / 分区 / TOCTOU 等）看 `AGENTS.md` 开头的「术语表」。

**本版（2026-11-12 定稿）需要重读的条目**

| 条目 | 现在的读法 |
|---|---|
| 21 / 79（模块没进编译） | 仍然成立，而且迁移拆成三个 crate 后**更容易踩**：注册错 crate 的表会建到别的库（§13） |
| 95 / 96 / 97 / 103（入驻申请表的状态机与 CHECK） | 设计已定（§11.4），申请表已建。四条教训都直接适用：准入 / 经营两个生命周期不能共用一列、事件时刻不留 INSERT 默认值、CHECK 挡「改了一半」、审批通过必须**同一事务**里建店铺和店主账号 |
| 118（六个 `Checking <crate>`） | crate 清单变了（`common` + 四个服务 + 三个 migration）。判据改成：`cargo check --workspace` 输出里的 `Checking` 数与 `cargo metadata --no-deps` 的 `workspace_members` **一样多** |
| 105 / 106 / 104（cookie / SSR） | 全部仍然成立，而且现在**更关键** —— 定稿把认证整个押在 httpOnly Cookie 上（§4、§17） |
| 109（Nuxt 默认 3000 撞端口） | 已经不撞了（后端挪到 8080），但结论照样成立：**任何 dev server 都要显式配端口 + `strictPort`**，否则会静默 +1（踩坑 115） |
| 112（Garage / MinIO 镜像下架） | 对象存储已经接回（Garage，见 §11.6），但通用教训留着：**「AI 推荐某个自建服务」这句话本身会过期，动手前 `docker manifest inspect` 确认镜像还在** |


## 环境 / 配置

6. **`dotenv().ok()` 必须调用**：`.env` 只是磁盘文件，不调用就不会加载进环境变量，`env::var` 读到空 → `expect` panic
7. **`.env` 键名与代码一致**：`env::var("VALKEY_URL")` 与 `.env` 里的键必须一字不差
8. **`cargo add` 代替手写依赖**：手写 `version = "latest"` / 乱用 `full` feature 必翻车
9. **Rust 模块两种写法等价**：`src/config.rs` 与 `src/config/mod.rs`，`mod config;` 都能找到 —— 所以「文件搬家成目录」是零成本重构（2026-11-09 那次全靠这条）
11. **`expect` 是 panic 不是打印**：只用在**启动阶段**（读配置、连库）；请求处理函数里绝不能用
12. **配置层禁用 `unwrap_or_default()`**：读不到会给空字符串，错误信息跟根因无关；配置缺失就该 `expect` 快速失败
13. **`Database::connect` 是 async fn**：忘 `.await` 拿到的是 Future 不是连接
16. **sea-orm-cli 的工作目录**：默认找 `./migration`，必须在项目根运行；`migrate up` 要 `-u` 传 URL（**CLI 不读 .env**）
17. **Cargo workspace**：`migration/` 是独立 crate，根 Cargo.toml 需 `[workspace] members = ["migration"]`
21. **⚠️ sea-orm-cli 生成只做一半**：
    - `generate entity` 会自动加 `mod`，但**不会**在 `src/main.rs` 加 `mod model;`，不补则不参与编译
    - `migrate generate` 会建文件，并**自动追加 `mod ...;`**（sea-orm-cli 2.0.2 实测；追加在 `lib.rs` **末尾**，不在顶部），
      但**不会**往 `migrations()` 的 `vec![]` 里加 `Box::new(...)` —— 不补则迁移静默不跑
    - 兜底验证：`\dt` 查 PG + `select * from seaql_migrations`

> 编号有空洞（1-5、10、14-15、18-20、36、67-68 已删）—— 那些是 Docker / Git 的通用常识，和本项目无关。
> 编号保留不复用，因为正文里按编号引用踩坑。

## 架构 / 选型

22. **`valkey` crate 是陷阱**：官方库但停在 `0.0.0-alpha5`（2024-12）后再无更新，且是**同步驱动**（要配 `spawn_blocking`）。改用 **`redis`（redis-rs）1.8**（Valkey 走同样的 RESP 协议；fred 用过一段，11-15 换掉，理由见踩坑 128）
23. **⚠️ `sea-orm` 的 default features 里【没有驱动】**
    - **版本更正（2.0.4 实测）**：默认 13 个 feature 全是类型映射（`with-chrono` / `with-uuid` / `with-json` / `with-time` / `with-rust_decimal`）
      + `macros` + `stream` + `sqlite-use-returning-for-3_35`，**`sqlx-*` 和 `runtime-*` 一个都没有**。
      所以 `cargo add sea-orm` 之后 `Database::connect` 会失败 —— 不是配置错，是根本没编进驱动。
    - 「默认拖进 sqlite + async-std」是 1.x 的结论，**2.x 已不成立**（同踩坑 89：版本升级要重验老结论）。
    - **结论仍然成立**：显式写 `--no-default-features --features runtime-tokio-rustls,sqlx-postgres,macros,with-uuid,with-chrono`。
      但理由变了 —— 不是「甩掉脏东西」，是「default 缺关键件，而且类型映射只挑需要的能省编译」。
    - 查法（不用背）：`cargo add sea-orm --dry-run` 看默认开什么；docs.rs 的 **Feature flags** 页看全集；
      `cargo tree -e features -p <crate>` 看实际开了什么。
24. **sea-orm-cli 编译极慢**：`cargo install` 必须带 `--no-default-features --features sqlx-postgres,runtime-tokio-rustls`，否则编全数据库驱动
25. **CLI 与库版本要对齐**：sea-orm 2.0.3 + sea-orm-cli 2.0.2 能跑，但报怪错时先 `cargo install sea-orm-cli --version <对齐> --force` 重装

## sea-orm 实战

26. **sea-query 的 `ColumnDef` 默认是 NOT NULL**：反直觉。`string("x")` 生成 `varchar NOT NULL`，**要可空必须显式 `.null()`**。踩坑路径：建表时忘写 `.null()` → PG 里成了 not null → 已有数据只能追加迁移
27. **时间列用 `timestamp_with_time_zone`**：PG 的 `timestamp` 不带时区，同一串字面值从北京写入和伦敦写入含义差 8 小时，数据本身无法分辨。`timestamptz` 内部统一按 UTC 存
28. **DEFAULT 只在 INSERT 生效**：`update_time default current_timestamp()` 不会在 UPDATE 时刷新。要么应用层手动 `Set(now)`，要么建 PG 触发器
29. **函数参数不能用裸 `str`**：str 是不定长类型（DST），函数参数编译期必须确定大小；`&str`（胖指针）才是正确写法
30. **枚举变体用双冒号路径**：`Column::Username` —— `Column.eq(...)` 报 `expected value, found enum`；同套路还有 `Option::Some`、`Order::Desc`
31. **ActiveModel 三态 + Set 不在 prelude**：`Set(Some(v))` / `Set(None)` / 不碰（into() 自带的 Unchanged，UPDATE 不含该列）；`Set` 要手动 `use sea_orm::Set;`
32. **Option 字段写库要包一层**：可空列在 Model 里是 `Option<T>`，设值必须 `Set(Some(...))`；想写 NULL 用 `Set(None)` —— 不设字段 ≠ 写 NULL
33. **复制粘贴是字段名 bug 的温床**：六个 update 方法复制后忘改字段名，全写成 password_hash，且 `cargo check` 照样绿 —— 模板代码写完逐字段自查
34. **ActiveValue 不能直接做算术**：`wallet.balance + amount` 报 `cannot add ActiveValue<Decimal>` —— 裸值先算好再 `into()` 再 `Set`（"先算后装"）
35. **glob import 撞名要靠别名**：两个模块的 `use xxx::*` 同时带进 Model/Entity/Column，报 `Model is ambiguous` —— 主实体 glob，次要实体用 `{Entity as Transactions, Model as TransactionModel, ...}` 点名加别名
37. **金额一律 Decimal，没有字面量**：`Decimal::ZERO` / `Decimal::ONE`，从字符串 parse（`"19.99".parse::<Decimal>()`）；绝不用 f64 存金额
38. **`Users::find_by_xxx` 便捷方法需要 `mock` feature**：没开就得用原始写法 `Users::find().filter(Column::Username.eq(v)).one(db)`。学习阶段不装 mock，用原始写法 —— ⚠️ **这条在 sea-orm 2.0.3 已不成立**（`find_by_id` 没有 mock gate），见踩坑 89
39. **migrate 模板的 `todo!()` 要删**：`migrate init` / `migrate generate` 生成的模板里带 `todo!()`，一执行就 panic
40. **回滚 `down()` 有数据时会失败**：`SET NOT NULL` 遇到 NULL 值直接报错 —— 这是**数据不允许回退**，不是迁移写错。表空时随便回退

## 事务与连接

41. **⚠️ 泛型挡不住"误传池"**：`find_wallet<C: ConnectionTrait>(db: &C, ...)` 在事务里传 `&db`（池）**照样编译通过**。真正的 bug 是"本该走事务的查询走了池"，会读到事务外的旧数据 → 检查失效 → 超卖
    - **防线 1（结构）**：事务体藏在方法内部，外部只传 `&db`（用来 begin），内部全部用 `&txn` —— 调用方没机会写错
    - **防线 2（命名）**：事务块内不出现 `db` 这个词，变量命名 `txn`，看到 `&db` 就是 smell
42. **`DatabaseConnection` 本身就是连接池**：`Pool<DB>(Arc<PoolInner<DB>>)`，`#[derive(Clone)]`。`db.clone()` 只是引用计数 +1，不新建连接、不复制数据。所以 AppState 到处传 db 零成本
43. **AppState 只有 `db` 一个字段时是空壳**：`DatabaseConnection` 本身已 `Clone`，axum 直接 `.with_state(db)` 就够。等 `cache`（fred client）/ `config` 加进来再抽 struct 才回本
44. **层依赖方向**：`handler`（外层）→ `service` → `store`（内层）→ `model`。反过来的信号是**某个内层模块 import 了外层的东西** —— 立刻警惕

## 错误处理

45. **错误类型按层归属（各层只说自己的语言）**

    | 错误类型 | 文件 | 变体 | 只管什么 |
    |---|---|---|---|
    | `StoreError` | `store/error.rs` | `NotFound` / `Technical` | 存储（2 个够了，其余是业务概念） |
    | `ServiceError` | `service/error.rs` | + `Business` / `InvalidParams` / `Conflict` / `Unauthorized` / `Forbidden` | 业务规则 |
    | `ApiError` | `handler/error.rs` | `Service(ServiceError)` | HTTP 状态码 |

    **为什么 store 只有 2 个变体**：`Conflict`（用户名重复）是 service 判定的 —— store 只负责「这行插进去没有」，它不知道什么叫「用户名」。实际写代码时发现 `Conflict` 全在 service 层构造，store 一次没用过，于是把业务变体上移。
46. **展平转换，不嵌套**：`ServiceError::Technical(DbErr)` 直接持有 sea-orm 的错误，**不**写 `ServiceError::Store(StoreError)`。嵌套会让 handler 的 match 变成三层 `ApiError::Service(ServiceError::Store(StoreError::Technical(e)))` —— 展平后只有两层。
47. **错误变体要带 payload**：`NotFound(String)` 而不是光秃秃的 `NotFound` —— 否则只能说「目标资源未找到」，说不出缺哪个。除 `Technical` 包 `DbErr` 外统一带 `String`
48. **`Display` 用 `[变体名]` 前缀 + payload 写完整句子**：`write!(f, "[Conflict] {msg}")`。前缀负责分类（日志可 grep），payload 负责细节，**不要重复分类词**（`[Conflict] 冲突：xxx` 是废话）。三个错误类型都遵守这条
49. **`From` 只包装、不拆解；`IntoResponse` 才 match**：`From<StoreError> for ServiceError` 一行 `Self::Store(value)` 即可，**不要在这里 match 每个变体** —— 变体→状态的映射写在 `IntoResponse` 里。两件事分两个地方做
50. **⚠️ 拼写错误只要前后一致就能编译**：变体名 `Bussiness`（多了个 s）+ Display 字符串 `"[Bussiness]"` 三处一致，`cargo check` 全绿、运行时也正常。编译器只管「这个名字存不存在」，不管拼得对不对 —— 只能靠 `grep '\[Business\]'` 搜不到日志时发现。**这是踩坑 23（复制粘贴字段名 bug）的姊妹篇**
51. **⚠️ 登录的错误消息必须模糊**：注册接口返「用户名 x 已被占用」「邮箱 y 已被注册」可以接受（用户自己填的，反馈清楚有用）；但**登录绝不能这样** —— 那等于告诉攻击者「这个用户名存在 / 这个邮箱注册过」，拿邮箱列表就能撞库。统一回「用户名或密码错误」
52. **⚠️ 先查后插有 TOCTOU 竞态**：两个并发请求用同一个 username，两边 `find_by_username` 都返 `None` 都通过查重，然后一个 INSERT 成功、另一个撞 unique 约束 → `DbErr::Exec` → 被 `From` 包成 `Technical` → **返 500 而不是 409**。低并发下够用，但这是**已知缺陷**不是 bug-free。两条修法：① 捕获 `DbErr::Exec` 判断 unique violation（要解析错误信息）② `INSERT ... ON CONFLICT DO NOTHING` + 检查影响行数（不解析错误文本，更干净）
53. **`Conflict`(409) vs `InvalidParams`(422) 的分界**：**422 = 「你发的东西本身有问题」**（格式、长度、类型）；**409 = 「你发的东西没问题，但当前状态不接受它」**（重复、撞约束、状态机不对）。将来「订单已支付不能取消」也是 `Conflict`

## handler / axum

54. **`?` 在尾部表达式位置要配 `Ok(...)`**：返回 `Result<T, E>` 的函数，尾部只有两种写法 —— ① 尾部表达式本身类型就是 `Result<T, E>`（错误类型**正好**是 E）② `Ok(expr?)`（靠 `?` 转换 + `Ok` 补壳）。`create_user(db, data).await` 类型是 `Result<Model, StoreError>` 而签名要 `Result<Model, ServiceError>` → 不匹配；`create_user(db, data).await?` 尾部类型是 `Model` → 也缺壳。**两个缺一不可**
55. **`match` 的左边会「顺手起变量」**：`Self::Store(StoreError::Conflict(msg))` 里的 `msg` 是模式的一部分 —— 它既在**测试形状**（我要 self 长这样）又在**绑定值**（把里面的 String 叫这个名字）。所以右边才能用 `msg`。加上 `let (status, message) = match ... { ... };` 是**两件独立的事**：match 选一个元组出来，let 再把元组拆成两个变量
56. **Rust 从外往里读方法链**：行尾的 `.into_response()` 作用在它**前面完整的表达式**上 —— `(status, Json(...)).into_response()` 是对**整个元组**调用，不是只对 `Json` 调用。看不懂时先往上找括号边界
57. **axum 的 `Json` 提取器自带错误码**：JSON 合法但字段不匹配 → **422**（`JsonDataError`）；JSON 语法错 → 400；缺 `Content-Type: application/json` → **415**。这三个不用自己写
58. **`Router` 方法顺序不能错**：`route()` → `layer()` → `with_state()`。`with_state` 必须最后（它终结 builder 链），`layer` 必须在 route 之后（否则拦不到路由）
59. **抽 router 层后 `main.rs` 应该零 HTTP 知识**：`TraceLayer` 这类中间件放在 `app()` 内部，`main.rs` 只剩「init 日志 → 读 Config → 连库 → 装配 → 绑端口 → serve」。判据：`main.rs` 里除 `router::app(db)` 那一行之外不该出现任何 axum / tower 类型
60. **空的占位层要标在文档里**：项目早期的 `cache/mod.rs` 曾是 0 字节，`Config.valkey_url` 已读进来但无人使用，fred 依赖装了零引用。文档写明「空壳，待建」比假装它不存在好 —— 免得下次以为是已完成的活

## 归一化与校验（register 的实战）

61. **⚠️ 加归一化规则不改历史数据 → 库里留下脏数据**：给 `username` / `email` 加 `to_lowercase()` 后，**规则只对新写入生效**。旧数据原样躺着 —— 实测库里同时存在 `alice` 和 `ALICE`，而查重只认小写，于是新注册 `ALICE` 会撞上已有的 `alice` 但库里的历史 `ALICE` 永远占着坑
    - 修法（本地/测试库）：`DELETE FROM users WHERE username != lower(username)`
    - 修法（真库）：追加迁移 `UPDATE users SET username = lower(username)` —— **但可能撞 unique 约束**，得先`SELECT` 探明哪些会撞、合并还是改名
    - 教训：归一化规则的变更和 schema 变更一样，**必须配一条迁移**，不能只改代码
62. **⚠️ 归一化必须在所有入口统一做**：注册时做了 `trim()` + `to_lowercase()`，**将来登录查重必须做一模一样的处理**，否则用户输 `Alice` 登不上（库里存的是 `alice`）。凡是「写的时候归一化」，所有读路径都得跟上
63. **`chars().count()` 数字符不是字节**：`"密码密码"` 是 4 个字符（8 字节），`len()` 会算成 8 从而误放行，`chars().count()` 算 4 正确拒绝。反过来汉字在「至少 8 位」的规则下天然占便宜（8 个汉字 ≈ 英文 16+ 字符强度）—— 这是取舍不是 bug
64. **⚠️ 布尔判断写反编译器抓不到**：`if is_valid_email(x) { return Err("格式不正确") }` —— 逻辑正好颠倒，合法邮箱被拒、垃圾邮箱放行，而 `bool` 类型合法所以编译全绿。**同类：踩坑 50（拼写一致就能编译）**。写完 `if` 条件后**逐条代入正常值和异常值各验一遍**
65. **正则永远不要在循环里编译**：`Regex::new` 要几微秒到几毫秒。官方推荐用 `static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"...").unwrap())` —— `static` 定义在函数内部也行，全局只初始化一次
66. **⚠️ 用户输入绝不能当正则**：`Regex::new(用户输入)` 会因非法语法 panic，那是 DoS 攻击面。`.unwrap()` 只在「模式是手写常量」时安全

## 缓存 / fred 实战

> ⚠️ **69–73 是 fred 时代的记录**（2026-11-15 已换成 redis-rs，理由见踩坑 128）。
> 具体结论不再适用，但三条教训通用：① 返回 `JoinHandle` 的函数，`await` 它等的是**任务结束**
> 而不是「任务开始」；② trait 方法必须 `use` 了 trait 才看得到；③ **返回类型是泛型的函数，
> 你不用那个返回值时就必须标类型**（`let _: () = ...`），否则编译器把它落成 `!`，
> 报一个和真实原因毫无关系的错。留着是为了这三条。

69. **⚠️ fred 的 `connect()` 绝对不能 `await`**：`connect()` 返回 `ConnectHandle = JoinHandle<Result<(), Error>>`，fred 源码注释明说它「resolve 于连接**关闭**时」—— await 它会永久挂起。症状是**程序静默卡死**：没有 panic、没有日志、退出码 124，极易误诊。正确用法是**两步**：
    ```rust
    client.connect();                     // 启动后台连接任务（同步调用）
    client.wait_for_connect().await?;      // 这个才是「等连上」
    ```
    初次尝试过 `connect().await.expect()` 和链式写法，全部踩坑。**看到 `JoinHandle` 就要警觉**：它包的是「任务的结果」，不是「任务做完了」。
    > **fred 10 新增了 `init()`**：它是 `connect()` + `wait_for_connect()` 的简写，
    > `let conn_task = client.init().await?;` —— 注意 **`.await` 的是 `init()`，返回的 `ConnectHandle` 仍然不能 await**（要留到 `quit()` 之后再 await，或者干脆不管它）。
    > ✅ `valkey://` scheme 从 fred 10.0 起直接支持（`Config::from_url` 认 `redis|valkey`），不用改写成 `redis://`。
70. **`ClientLike` trait 必须导入**：`connect()` / `wait_for_connect()` 是 trait 方法，不是 `Client` 的 inherent 方法。`use fred::interfaces::ClientLike;` —— 而且**每个用到命令的模块都要自己导一次**（trait 作用域不跨模块）。
71. **`get` 必须显式标注目标类型**：`let v: Option<i32> = client.get(key).await?;` —— fred 靠 `R: FromValue` 决定怎么把字节解析成你的类型，标注了才推得出来。少了标注报 `type annotations needed`。
72. **不需要的返回值用 `let _: () = ...` 消掉**：`set` / `del` 的返回类型 `R` 只出现在返回值里，不标注编译器推不出来。标 `()` 表示「我不关心回了什么，只关心有没有报错」。
73. **`format!` 里写错括号会静默出错**：`format!("[KEY_PREFIX] {token}")` —— 方括号是**字面量**，不会插值！结果是 `"[KEY_PREFIX] abc123"`，而常量 `KEY_PREFIX` 变成未使用（编译器会警告 `constant is never used`，这是发现它的信号）。**哨兵**：写完 `format!` 后，凡是不该出现在输出里的常量名都要检查。
74. **⚠️ 日志分类（Display 前缀）和变体名是两件事**：`ServiceError` 的 `Database` / `Cache` 两个变体在 `Display` 里**都打 `[Technical]` 前缀** —— 因为「这是技术故障」才是日志要回答的问题，来源靠**模式匹配**判断，不靠**字符串**。想统一日志，就统一 Display 前缀；**别为了统一字符串去搞 `Box<dyn Error>`**（那是过度设计，曾在这个问题上绕了弯路）。
75. **响应信封里 HTTP 状态码和 body 的 `code` 必须一致**：包了 `ApiResponse` 也**不能一律返 200**。HTTP 状态码给机器看（nginx / 监控 / HTTP 库的重试逻辑），body 的 code 给前端逻辑看。实现方式：`IntoResponse` 里 `StatusCode::from_u16(self.code)` 反推，**同一个字段驱动两处**，不可能不一致。
76. **目录名别 stutter（service/user_service 实录）**：`src/service/user_service/{user,login}.rs` 里 `service` 说了两遍。父目录 `service/` 已经说明层次，子级只该说「哪个实体」。改名为 `service/user/mod.rs` 后调用路径从 `crate::service::user_store::` 变成 `crate::service::user::`，**少一层纯为命名的目录**。
77. **URL 不认识你的代码结构**：`.route("handler/register", ...)` 把目录名写进了 URL。URL 是 API 契约，文件放哪不该影响它 —— 函数在 `handler/user/register.rs`，URL 叫 `/register` 完全没问题。另外**路由必须以 `/` 开头**，少了就是静默 404。

## 三端重构期的坑（2026-10-15 起）

78. **⚠️ 有副作用的代码写在「判定」之前 = 孤儿数据**：`merchant_login` 里 `generate()` + `save(cache, &token, ...)` 写在 `match merchant.status` **之前**。于是 Pending/Frozen/Rejected 的商户**登录失败**（返 5xx/4xx），但 Valkey 里留了个 24h 后才过期的 token —— 谁也不知道它存在、谁也用不掉
    - **通用教训**：任何「写外部系统」的动作（DB insert / cache set / 发消息 / 发邮件）都必须**放在所有判定通过之后**。先算出 `token`，判完状态再 `save()`
    - **自查手法**：在函数里搜 `save(` / `insert(` / `send(`，逐个问「这一行的前面，所有失败分支都走完了吗？」
    - **姊妹篇**：踩坑 52 的 TOCTOU —— 同样是「判定」和「副作用」的先后顺序问题
79. **⚠️ 空 `mod.rs` 让整个子目录「静默蒸发」**：`service/backoffice/mod.rs` 是 **0 字节**，没有 `pub mod user;` —— 于是 `service/backoffice/user/mod.rs` 里那 97 行代码**根本不参与编译**。`cargo check` 全绿、`grep` 能搜到内容、`git` 里文件好好躺着，但**一行都没跑**
    - 根因和踩坑 21 同源：**「文件存在」不等于「代码在编译」**。Rust 的模块是**从 `mod.rs` 出发向下递归**的，父目录不声明 = 子文件不存在
    - **哨兵**：`git status` 显示某个文件「存在」，但 `cargo check` 从没报过它的任何 warning（死代码也会 warning）→ 它不在编译范围里
    - **自查手法**：`cargo check 2>&1 | grep <文件名关键词>` —— 零输出就说明它没进编译
    - 对照组：`service/backoffice/mod.rs` 0 字节 → 子目录蒸发；`handler/backoffice/mod.rs` 1 字节（一个换行）→ 同样蒸发。**父 `mod.rs` 空 = 子目录白建**
80. **⚠️ 三端拷贝是踩坑 33 的跨端版本**：`service/backoffice/user/mod.rs` 是 `service/customer/user/mod.rs` 的**逐字节拷贝**（`diff` 结果完全一致，97 行）。`register` / `login` / `validate` / `is_valid_email` / `MIN_PASSWORD_LEN` 全部重复
    - 三端查的是**同一张 `users` 表**，登录逻辑本该只有一份
    - 将来改密码规则要同时改三处，**忘一处就是 bug**，而且编译器完全不会提示（每个副本都自洽）
    - **判断标准**：拷贝之前先问「这两份的**差异**是什么？」。差异 = 零 → 不该拷贝；差异 = 一条额外规则 → 应该抽公共部分，端里只留那一条
81. **`store` 和 `service` 的分组维度不同**：`store/user/mod.rs` 只有领域一层（表/聚合），`service/customer/auth/mod.rs` 是「端 + 领域」两层。差别是**有意的** —— 顾客和商户共用 `users` 表，store 里没法按端拆 —— 但会带来「两个层里 `user` 的位置不一样」的认知成本。
    - ⚠️ **2026-11-08 / 11-09 修订**：store 不再是「一律平铺」，也不再混用文件与目录 —— **每个领域一个目录**（`store/user/mod.rs`、`store/product/{write,read}.rs`），见「store 按领域分组」一节。
    - 附带代价：`verify_password` 是纯 argon2 计算、不碰 DB，严格说**不属于任何一张表**，却被塞在 `store/user/mod.rs` 里。**将来该上提到 `service/common/`**
82. **⚠️ `cargo check` 不报错 ≠ 逻辑对**：本次 18 个 warning 里，**类型/借用层面的错误一个都没有**，但藏着 1 个真 bug（孤儿 token）、1 个拼写错误（`ceate_merchant`）、1 个没进编译的子目录（踩坑 79）。编译器只管**类型和借用**，语义错误、命名错误、装配错误一概不管
    - **对策**：每个 WIP 阶段收尾都跑一遍 `cargo check 2>&1 | grep warning`，把 warning 清单当 TODO 清单逐条消
83. **`store` 方法参数顺序要成对记**：`verify_password(stored_hash, plain)` —— **哈希在前**。而 `create_user(db, data)` 里 `data.password` 是**明文**（store 内部自己哈希）。两个函数的「密码参数」位置正好相反，记混了编译能过、运行必错
    - 记忆锚点：凡是「已经存好的值」当查询条件（`find_by_username`），第一个参数就是它；凡是「要写进去的值」（`NewUser.password`），就是明文
84. **⚠️ 空壳层比没有更危险**：`service/backoffice/`（97 行拷贝，不参与编译）、`handler/backoffice/mod.rs`（1 字节）、`store/merchant.rs`（曾经有 3 个未用 import + 1 个拼写错误的方法，且**从未被调用**）—— 这些「看起来已经做了」的代码，grep 得到、编辑器里能看到，但**不参与编译或从未执行**
    - 文档写明「⚠️ WIP：不参与编译」比假装它不存在好 —— 免得下次以为是已完成的活（对照踩坑 60）
85. **⚠️ 根 crate 的 sea-orm features 靠「workspace feature 统一」白拿**：根 `Cargo.toml` 只声明了 `["sqlx-postgres", "runtime-tokio-rustls"]`，而 `with-chrono` / `with-uuid` / `macros` 这些**只在 `migration/Cargo.toml` 里声明**。主 crate 能编译，是因为 cargo 把同一 workspace 内所有成员的 feature 求了并集
    - **危险之处**：哪天上游改了这个「求并集」的行为（或把 migration 拆出 workspace），主 crate 立刻一堆 `cannot find type Uuid` / `DateTimeWithTimeZone`
    - **正解**：根 crate 的 features 必须**自己写全**，不能依赖别的成员顺带打开
    - **姊妹篇**：踩坑 23 —— 那次是「别用 default features（会拖进 sqlite + async-std）」，这次是「别用别人的 features」
86. **⚠️ 归一化在 register 和 login 之间不对称**：`login` 做了 `trim().to_lowercase()`，`register` **只做了 `trim()`**（`service/customer/user/mod.rs:46-47`）。后果：注册 `ALICE` 存成 `ALICE`，登录 `Alice` 转成 `alice` 去查 —— **查不到**
    - 这正是踩坑 62 说的「归一化必须在所有入口统一做」，文档里写了规则，代码里没落实
    - **哨兵**：改任何一处归一化规则，`grep -rn "to_lowercase" src/` 看**每一处**的调用方是不是都跟着对齐了
    - 附带：库里已经有 `alice` / `ALICE` 混存的脏数据（踩坑 61），修代码前先想好要不要配迁移

## axum 提取器 / uuid 类型（2026-10-21 认证闭环）

87. **⚠️ `&Uuid` 不能 `into()` 成 `Uuid`**：`uuid` crate **没有** `impl From<&Uuid> for Uuid`（对比 std 给 `String`/`Vec<T>` 都提供了 `From<&T>`），所以 `user_id.into()`（`user_id: &Uuid`，目标 `Uuid`）**编译不过**。`Uuid` 是 `Copy` → 用 `*user_id`
    - **连带**：`Column::Id.eq(*user_id)` 里 `UuidColumn::eq` 的约束是 `V: Into<Uuid>`（sea-orm 2.x 的**类型化列**，`src/entity/column/types/with_uuid.rs`）
88. **`clone()` 在引用上的返回值是"推"出来的**：`user_id: &Uuid` 时 `user_id.clone()` 返回 **`Uuid` 而不是 `&Uuid`** —— 方法解析先试 `Uuid::clone`（接收者 `&Uuid` 刚好匹配），`<&Uuid>::clone` 需要接收者 `&&Uuid`（多一次自动引用，优先级更低）
    - 能编译，但类型不是写出来的 → 读代码时容易看错。**`Uuid` 是 `Copy`，直接 `*user_id`**（clippy 的 `clone_on_copy` 也会盯上 clone 写法）
89. **⚠️ 踩坑 38 在 sea-orm 2.0.3 已经不成立**：查 `sea-orm-2.0.3/src/entity/base_entity.rs`，`EntityTrait::find_by_id` **没有** `mock` gate（`mock` feature 只 gate `DatabaseConnection::from_mock` 那类），所以 `Users::find_by_id(uuid)` 在本项目**可用**。踩坑 38 是 1.x 时期的结论 —— **版本升级后要重新验证老结论**
    - 顺带：`find_by_id` 自带主键条件，再 `.filter(Column::Id.eq(...))` 是重复的
90. **⚠️ store 层的 `NotFound` 变体大概是死代码**：`find_by_xxx` 按约定返 `Option`（不是 `Result`），store 层**根本不会**返回 NotFound —— 「查不到」由 service 层翻成 `ServiceError::NotFound` → 404。所以 AGENTS.md 里「`GET /users/{id}` 会用上 `StoreError::NotFound`」的说法是错的（除非给 store 加一个 `get_by_id` 返 `Result`）
91. **提取器（extractor）是 axum 的核心抽象**：`State` / `Json` / `Path` / `Query` 全是提取器 = 「从请求里取一份数据交给 handler」
    - 自己写一个 = 实现 `FromRequestParts`（trait 在 **axum-core** 里，axum 只是再导出；trait 方法声明为 `-> impl Future + Send`，**实现时可以用 `async fn`**）
    - **为什么用 `FromRequestParts` 不用 `FromRequest`**：前者不消费 body，能排在 `Json` 前面；后者只能当最后一个参数
    - `type Rejection` = 「提取失败时返回什么」，本项目选 `ApiError`（实现了 `IntoResponse`），于是 401 走统一信封
    - `Router<S>` 的 `S` 是**「还缺哪种 state」的编译期标记**：端文件返 `Router<AppState>`，`with_state` 一次性补成 `Router<()>`；**只有 `Router<()>` 实现了 `Service`**，所以没装配完的路由传不进 `axum::serve`
92. **⚠️ 同一个 DTO 在两个模块各定义一份 = 两个不同的 Rust 类型**：`UserResponse` 曾在 `register.rs` 和 `user/mod.rs` 各有一份 —— 编译能过，但改字段要改两处，且 `register_handler` / `me_handler` 返回的类型不是同一个
    - **正解**：公共 DTO 放该端的 `mod.rs`（`handler/customer/mod.rs`），子模块用绝对路径 `use crate::handler::customer::UserResponse;`（`super::` 只上跳一层，到不了端根）
    - **哨兵**：`grep -rn 'struct UserResponse' src/` 出现两次 = 重复定义

## 三端账号表与 token 分端（2026-10-26）

93. **⚠️ 「历史迁移不能改」这条规矩有适用边界**：删掉已应用的 `m20261015_120000_alter_users_id_to_uuid.rs`（四步改列类型），改成直接改 `m20220101_000001_create_table_users.rs` 的 `pk_auto("id")` → `pk_uuid("id")`，另加一条 `add_uuid_defaults` 迁移补默认值。
    - **为什么敢改**：本地开发库、库里无真实数据、没有其他环境依赖这套迁移。留着一串「建表 → 改主键 → 改默认值」的历史迁移反而更难读
    - **规矩修正**：**有真实数据 / 有其他环境后不可改**；本地空库可以重写。改动必须和「重建开发库」这件事一起做（`docker compose down -v` + 重新 `migrate up`）
    - **哨兵**：改历史迁移后 `select * from seaql_migrations` 里的记录会和新文件对不上 → 只能重建库，别试图手工改迁移表
94. **⚠️ token 必须带端类型，否则跨端串用**：token value 只存 `user_id` 时，**顾客的 token 能直接打到 `/merchant/me`** —— 因为三端（顾客 / 商户）共用 `users` 表，提取器查得到人就算通过。
    - **修法**：value 改成 `端:user_id`，提取器按端比对 kind，不符直接 401
    - **反面**：这是「token 语义 = 身份，不带端类型」这条老结论的反面 —— 当时的理由是「商户状态会变，缓存角色会失真」，但**端类型不是角色**：端类型是**不变的**（顾客永远是顾客），商户的**状态**才需要每次查库
    - **推论**：token 里放「不变的」事实（哪一端），不放「会变的」事实（当前状态、权限）
95. **⚠️ 两张表各带一个 status = 两个真相来源**：`merchants.status` 和 `merchant_applications.status` 曾经**共用同一个 `MerchantStatus` 枚举**（pending/active/frozen/rejected），描述同一件事的两个视角。
    - **症状**：申请单上永远不会出现 `active/frozen`（"申请单被冻结"没有意义）；商户上永远用不到 `pending/rejected`（商户行是审核通过才创建的）→ 一半是死值
    - **✅ 已解决（2026-10-31）**：拆成两个枚举 —— `application_status`（pending/approved/rejected）管审核结论，`merchant_status`（active/frozen）管营业资格
    - **泛化**：同一件事拆成两张表时，**状态列不能各留一份**；更进一步，**一个枚举不能服务两个生命周期不同步的状态机**——改一个会污染另一个（加个 `withdrawn` 就同时出现在商户上）
    - **判据**：问「这些值在这个上下文里会真的出现吗？」。出现不了的就是死值，说明枚举借错了
96. **⚠️ 申请表和商户实体断链**：顾客 `POST /merchant/apply` 只写 `merchant_applications`；商户登录查的却是 `merchants` 表要求 `status == Active`。于是**审核通过了商户还是登不上**（`merchants` 行根本不存在 → `NotFound「你不是商户」`）。
    - **根因**：`store::merchant::create_merchant` 写好了但**从没被调用过** —— 编译器不报这个错（pub 函数不算 dead code），只有 `cargo check` 的 warning 提示
    - **✅ 已解决（2026-10-31）**：`approve_application` 在同一个事务里做两件事 —— 改申请单状态 + `create_merchant`（status = active）。实测审核通过后商户**立刻能登录**
    - **自查手法**：写完一条链路后，把涉及的**每张表的写入路径画一遍**，确认没有哪一步只读不写
97. **⚠️ 「事件发生时刻」字段不能有 INSERT 默认值**：`merchant_applications.reviewed_at` 建表时给了 `default current_timestamp()` → **未审核的行也有值**，看数据像审核过。
    - **判据**：`create_time`（行什么时候建）可以有默认值；`reviewed_at`（某件事什么时候发生）**只能由那件事发生时写入**
    - **✅ 已解决（2026-10-31）**：`reviewed_by` / `reviewed_at` 在建表迁移里就写成**可空、无默认值**（原 `m20261025_050002` 迁移已删除，内容并入建表）
    - **同款坑**：`update_time default current_timestamp()` 也不会在 UPDATE 时刷新（踩坑 28）
98. **⚠️ 换表时复制粘贴「查错列」**：后台注册从 `users` 切到 `backoffice_users` 独立表时，邮箱查重一度查成了 username 列 —— 编译全绿、逻辑全错（永远查不到已注册的邮箱 → 409 失效）。
    - **哨兵**：每个 `find_by_xxx` 的实现里，`.filter(Column::Yyy.eq(...))` 的列名必须和函数名里的 xxx **逐字对应**。换表时这些函数**名字相似但表不同** → 最容易看错
    - **姊妹篇**：踩坑 33（复制粘贴字段名 bug）、踩坑 82（`cargo check` 全绿 ≠ 逻辑对）

## 审核链路与分页（2026-10-31）

99. **⚠️ 裸 `DbErr` 进不了 service **：`ServiceError` 有 `Database(DbErr)` 变体，但**没有 `From<DbErr>`** —— 因为以前 `DbErr` 总是先被 store 包成 `StoreError` 再上来。第一次在 service 里直接调 sea-orm（`db.begin()` / `txn.commit()`）就报 `? couldn't convert the error to ServiceError`。
    - **修法**：补 `impl From<DbErr> for ServiceError { Self::Database(value) }`
    - **教训**：错误类型有变体 ≠ 有转换。**新引入一条"绕过 store 的调用"时，先想它的错误怎么上来**
100. **⚠️ 事务体里误传 `db` 编译能过、回滚失效**（踩坑 41 的现场版）：`approve_application` 里所有 store 调用必须传 `&txn`。写成 `&db` 照样编译通过，但每个写操作都自成事务 —— 中途失败时前后不一致。
    - **自查**：事务块内搜 `db` 这个词，**只应出现在 `db.begin()` 那一行**
    - **配套**：`return Err(...)` 不需要手动 `txn.rollback()` —— `txn` 被 drop 时自动回滚；写 `rollback` 反而在 `?` 之后不可达
101. **⚠️ 分页的三个必踩点**：
    - **排序必须稳定**：只 `order_by_desc(create_time)` 时，同一毫秒插入的行顺序不定 → 翻页重复/漏数据。加 `order_by_desc(Column::Id)` 做 tiebreaker（sea-orm 的 `Paginator` 文档也明写「没有 ORDER BY 翻页结果不确定」）
    - **`fetch_page` 是 0 基**：HTTP 的 `page=1` 要 `fetch_page(page - 1)`，用 `saturating_sub(1)` 防 `page=0` 下溢 panic
    - **`page_size` 要有上限**：`page_size.max(1)` 防 `LIMIT 0`（store 只管不炸），`clamp(1, 100)` 是业务规则（service 管）
102. **⚠️ `num_items()` 的正确性依赖关系方向**：`find_also_related` + `paginate` 时，`num_items()` 生成的 `COUNT(*)` 带 JOIN。**N:1**（申请单 → 一个用户）不会膨胀，count 正确；换成 **1:N**（用户 → 多条申请）就会重复计数。
    - **判据**：看 `find_also_related`（also = 一个，N:1）还是 `find_with_related`（with = 一堆，1:N）。后者 + `num_items` = 错的
103. **CHECK 约束能挡住「改了一半」的更新**：`chk_merchant_applications_review_consistency` 要求「非 pending 必须有 `reviewed_by` + `reviewed_at`」。
    - 实测 `update ... set status='approved'` 但没写审核人 → PG 直接报 `violates check constraint`
    - **价值**：把一个三天后才发现的脏数据 bug，变成当场失败的请求
    - **代价**：写审核逻辑时必须三列一起写（`update_merchant_application_status` 已经这么做）

## 用户端 / Nuxt / cookie 认证（2026-11-02）

104. **⚠️ SSR 拿不到 `localStorage`，认证方式被逼着改**：Nuxt 服务端渲染时没有 `window`，读不到 `localStorage` 里的 token。硬要留 `localStorage` 的话，首屏永远是「未登录」，水合后才闪成登录态。
    - **唯一解**：token 放 **httpOnly cookie**，浏览器自动带，服务端 `useCookie` / `useRequestFetch` 都能读到
    - **顺带的收益**：`HttpOnly` 让 JS 读不到 → **XSS 偷不走 token**，比 `localStorage` 安全
    - **顺带的义务**：要配 `SameSite=Lax` 挡 CSRF；上线加 `Secure`
    - **教训**：技术选型（SSR）会反过来改架构（认证）——这种连锁要提前想，越晚改越痛

105. **⚠️ cookie 按域名共享，不看端口**：`localhost:5175` 写下的 cookie，浏览器会一起带到 `localhost:5173` / `localhost:5174` / `localhost:3000` 的请求上。
    - **症状**：用户端登录过之后，商户端接口突然 401——因为提取器「cookie 优先」，取到的是顾客 token，kind 不符
    - **修法**：提取器按端分开来源 —— `CustomerUser` 读 cookie + Bearer，`MerchantUser` / `BackofficeUser` **只读 Bearer**
    - **更彻底的修法**（将来上 HTTPS 时）：三个端用三个 cookie 名 + `SameSite=Strict`
    - **判据**：只要「一个域名下跑多个端」，就要问「这个 cookie 会被谁带走」

106. **⚠️ 服务端的 `fetch` 不会自动带浏览器 cookie**：浏览器里 `fetch('/api/x')` 会自动带，但 SSR 时是 **Node 进程**在请求，没有任何 cookie 可言。
    - **修法**：`useRequestFetch()` —— 它会把当前请求的 headers（含 cookie）转发给下游
    - **反例**：`$fetch('/api/x')` 在 SSR 下拿到的永远是未登录状态，而且**不报错**，只是数据不对（踩坑 82 的同类）
    - **哨兵**：SSR 页面「刷新后是未登录、点一下路由才变登录」= 几乎一定是这个

107. **`/api` 前缀要在代理层剥掉**：前端打 `/api/customer/me`，后端路由是 `/customer/me`。
    - Vite：`proxy: { '/api': { target, rewrite: p => p.replace(/^\/api/, '') } }`
    - Nitro：`routeRules: { '/api/**': { proxy: 'http://localhost:3000/**' } }` —— **目标里的 `/**` 就是干这个的**
    - 直接用 `devProxy` 不会剥前缀，会变成 `:3000/api/customer/me` → 404

108. **⚠️ `app.vue` 里没有 `<NuxtLayout>`，`layouts/` 完全不生效**：`layouts/default.vue` 写得再对也没用，因为没人去套它。
    - 正确：`<NuxtLayout><NuxtPage /></NuxtLayout>`
    - **症状**：顶栏/页脚不出现，页面「看起来很空」，但控制台零报错
    - **同类**：`pages/` 目录不存在时，所有 URL 都 404 —— Nuxt 的文件即路由是**目录驱动**的，不建目录就没有任何路由

109. **Nuxt 默认端口是 `3000`，和 Axum 撞**：不配 `devServer.port` 的话，`bun run dev` 会报端口占用或者抢掉后端的端口。
    - 约定：后端 `3000`、运营后台 `5173`、商户端 `5174`、用户端 `5175`

110. **`modules` 是数组，不是对象**：写 `modules: { '@pinia/nuxt' }` 会报 `Object literal may only specify known properties, and ''@pinia/nuxt'' does not exist in type ...` —— 这个报错读起来像是「模组没装」，其实是「括号写错了」。
    - 正确：`modules: ['@pinia/nuxt']`

111. **⚠️ 千万别用 `pkill -f 'nuxt dev'`**：`pkill -f` 匹配的是**整条命令行**，而你执行的那条 shell 命令本身就包含 `nuxt dev` 这几个字 → **把自己杀了**（表现：`Killed by SIGTERM`，命令没有任何输出）。
    - 用 `pkill -x <进程名>`，或者记 PID 杀 PID
    - 更稳的起后台服务方式：`nohup bun run dev > /tmp/storefront.log 2>&1 &`

## 对象存储与三个前端（2026-11-03 ~ 11-06）

112. **⚠️ MinIO 的 Docker 镜像已经下架**：`minio/minio` 在 Docker Hub 返回 **404**，`bitnami/minio` 仓库还在但 **0 个 tag**，`quay.io/minio/minio` 要登录（401）。
    - **改用 Garage**（`dxflrs/garage:v2.5.0`）：S3 兼容、单节点、镜像只有 20MB
    - **代价**：没有网页控制台，建桶/发密钥全走命令行：
      ```bash
      garage layout assign -z dc1 -c 1G <node-id>
      garage layout apply --version 1
      garage key create runeshop-app
      garage bucket create avatars
      garage bucket allow --read --write --owner avatars --key runeshop-app
      garage bucket website --allow avatars
      ```
    - **website 模式是子域名分桶**：配了 `root_domain = ".localhost"` 之后，访问路径是
      `http://avatars.localhost:3902/<key>`，**不是** `http://localhost:3902/avatars/<key>`
    - **教训**：「AI 推荐某个流行的自建服务」这句建议本身会过期。动手前先 `docker manifest inspect <image>` 确认镜像还在

113. **⚠️ 全角字符会让编译器报一个完全不相干的错**：`}；`（全角分号）写进 Rust 文件，`cargo check` 的报错指向的是周围语法，不会告诉你「这是全角字符」。这次是一个全角分号被提交并推到了远端，本地修好才发现 master 上那份编译不过。
    - 中文输入法状态下写代码，标点很容易被自动转成全角
    - 高危字符：`;` `；`、`:` `：`、`(` `（`、`"` `"` `"`
    - **自查**：`grep -rnP '[\x{FF1B}\x{FF1A}\x{FF08}\x{FF09}\x{FF0C}]' src/`（全角分号/冒号/括号/逗号）
    - **哨兵**：报错位置看着完全正常 → 用 `cat -A` 或 `hexdump` 看那几个字节

114. **⚠️ `vue-tsc` 在组件 slot 内对 `reactive` + `v-model` 会误报 `.value`**：报错形如
    `Property 'value' does not exist on type '{ username: string; password: string; }'`，指向 `v-model="form.username"`。
    - **触发条件**（探针实测）：`reactive` 对象 + `v-model` + **写在组件 `<slot>` 里**。裸在页面里写不报，`ref` 写在 slot 里也不报
    - **这是工具缺陷，不是运行时问题**（Vue 运行时完全正常）
    - **修法**：表单变量改用 `ref`（模板自动解包，`v-model="form.username"` 一行不用改），脚本里补 `.value`
    - 试过给组件加 `defineSlots` —— **不管用**
    - **判据**：先 `bun run type-check` 在命令行复现；能复现才是真问题，复现不了是编辑器缓存（踩坑 F1）

115. **⚠️ Vite 端口被占时会静默 +1，不报错**：`server.port = 5174` 只是"首选"，被占用就自动 5175、5176……于是你会遇到「服务起来了，但页面是另一个项目」。
    - **症状**：curl 某个端口拿到的是别的项目的 `<title>`
    - **诊断**：`ss -ltnp | grep -E ':(517[0-9])'` + `curl -s localhost:PORT | grep -o '<title>[^<]*</title>'`
    - **根治**：想要「占用了就报错」就设 `server.strictPort = true`
    - 别同时留多个 dev server；`Ctrl+C` 之外的启动方式（`nohup ... &`）最容易忘

116. **`vue-tsc` 3.x 不兼容 TypeScript 7**：装出来是 `typescript@7.x` 时报
    `ERR_PACKAGE_PATH_NOT_EXPORTED: Package subpath './lib/tsc'`，因为 TS 7 移除了这个路径。
    - 锁到 `typescript@5.9`；`operator` / `merchant` 现在用的是 6.0.3，**升 7 会撞同一堵墙**
    - 另外 `tsconfig` 里的 `baseUrl` 在 TS 6+ 已废弃，用 `paths` 相对 tsconfig 解析即可


## 前端 / Naive UI（2026-10 起）

- **F1. `tsgo` 扩展会让 Vue 的类型解析失败**：Zed 装了 TypeScript 原生版（`tsgo`）后，它占了 `typescript-ls` 槽位，`vue-language-server` 的 tsserver 转发被跳过（日志：`forwarding skipped: language server not found`），表现为 **`Cannot find module './App.vue'`**，而 `vue-tsc --build` 却是绿的。卸掉 tsgo 即恢复
    - **判据**：编辑器红线 + `bun run type-check` 干净 = 编辑器语言服务问题，别改代码
    - **前提**：`.vue` 不需要 `shims-vue.d.ts`（那是 Volar 之前的老办法，加了反而把所有组件类型退化）
- **F2. 组件名拼错 → 整块白屏，且 `vue-tsc` 不报**：`<n-layout-side>`（正确是 `n-layout-sider`）时，`unplugin-vue-components` 生成了 `import { NLayoutSide } from 'naive-ui'` → 浏览器报 `does not provide an export named 'NLayoutSide'` → **整个 .vue 模块加载失败**
    - `components.d.ts` 顶部有 `// @ts-nocheck`，所以类型检查抓不到
    - **对策**：关键组件**显式 import**（有补全、能跳转、拼错立刻标红），别全靠自动导入
    - **另一个坑**：`ttrigger="click"` 少写一个 t 不报错（透传成 DOM 属性），`n-dropdown` 回退到默认 hover 触发
- **F3. 布局父路由的 path 不要带名字**：`path: '/AdminLayout'` 会让 URL 变成 `/AdminLayout/applications`，且 `redirect: '/applications'` 匹配不到任何路由（child 的真实路径是父路径拼出来的）。父级用 `path: '/'` + `children`
- **F4. `n-data-table` 后端分页必须加 `remote`**：否则组件会自己再切一遍已分页的数据（"每页只有 1 条"）。`pagination.itemCount` 填后端返回的 `total`
- **F5. Naive UI 没有 CSS 文件**：它是 CSS-in-JS，**不要**写 `import 'naive-ui/dist/index.css'`（Element/Ant 的习惯）
- **F6. 抽屉/菜单在非组件上下文用不了 `useMessage()`**：http.ts 这类模块要弹提示得用 `createDiscreteApi(['message'])`
- **F7. dev server 出现"所有项目文件 404、只有 `/@vite/client` 200"** = 进程坏了（root 解析错），**重启即可**，不是代码问题
- **F8. `n-select` / `n-input` 的宽度用 Tailwind 改不动**：组件默认 `width: 100%`（或由主题决定），`class="w-36"` 会被组件自己的样式盖掉 → 用 `style="width: 140px"`
- **F9. Naive 的 `n-layout-content` 背景同理**：`class="bg-[#f6f7f9]"` 无效，要用 `content-style="background: #f6f7f9; padding: 24px"`；`n-layout-sider` 的整列底色也要加在 **sider 根元素**上（加在内层 `div.h-full` 上只覆盖内容高度——父层是 `auto` 高度，`h-full` 退化）

## 重写期：workspace 与本地环境（2026-11-11 晚，第 1 项）

117. **⚠️ PGDATA 卷被复用 → `docker-entrypoint-initdb.d/` 静默跳过**
    新写的 `docker-compose.yml` 里服务叫 `postgres`、卷叫 `pgdata`，算出来的卷名还是 `runeshop_pgdata` —— 跟旧项目**同名**，于是 docker 直接复用那个旧卷。
    entrypoint 看到 PGDATA 非空 → **整个 init 阶段跳过** → 三个库一个都没建，但容器状态是 `Up (healthy)`。
    - **症状**：`docker compose ps` 全绿，`\l` 里只有 `runeshop`
    - **根治**：换环境前先 `docker rm -f <容器>` + `docker volume rm <卷>`（容器挂在卷上时卷删不掉，顺序不能反）；或者直接 `docker compose down -v`
    - **诊断**：`docker compose logs postgres | grep -i initdb` —— 初始化阶段的输出全在里面，跑没跑一眼就看出来
    - **判据**：「容器起来了」和「初始化跑了」是**两件事**，必须分别验证（同踩坑 82）

118. **⚠️ 从 `cargo new` 到 workspace 的三个"编译过但不对"**
    一次性列出来，这三个都不会给出指向根因的报错：

    | 现象 | 根因 | 判据 |
    |---|---|---|
    | `failed to load manifest for workspace member .../crate/*` | `members = ["crate/*"]` 少个 `s`。**glob 匹配不到时 cargo 当字面路径去读** | 路径里出现 `*` 就是拼错了 |
    | `no targets specified in the manifest` | 根 `Cargo.toml` 里 `[package]` 没删。有 `[package]` 就等于声明"根目录也是个 crate"，cargo 去找 `src/main.rs` | 虚拟 manifest 只有 `[workspace]`，没有 `[package]` |
    | `version.workspace was set to true but workspace.package.version was not defined` | 成员用了 `.workspace = true`，但根里只有 `[package]`、没有 `[workspace.package]` | `[package]` → `[workspace.package]` 是**一张表的改名**，必须一次做完 |

    - **另外两件同源的事**：
      ① 六个 crate 全建成 `--lib` 时 `cargo check` 全绿、零 warning，但 `cargo run -p identity` 报 `a bin target must be available` —— lib 合法但**起不了服务**（踩坑 82 的现场版）
      ② `cargo new` 偶尔在 crate 里**自己 `git init`**（`crates/common/.git`），于是父仓库把它当 submodule，`git add` 报「没有检出一个提交」→ `rm -rf` 掉，再 `find . -name .git -not -path './.git'` 确认只剩仓库根一个
    - **验收判据**：不是看到 `Finished`，而是看到 **`Checking` 数量 == `workspace_members` 数量**（当前 3）；`cargo metadata --no-deps` 里成员数对得上

## 重写期：建库与迁移链路（2026-11-13）

119. **⚠️ sea-orm 2.0 的 `query_one` / `execute` 收 `&S`，且 `S` 必须是 `StatementBuilder`**
    原生 SQL（`Statement::from_sql_and_values`）**不是** `StatementBuilder`，所以 `query_one(&stmt)` 也不对。
    两个错会连着报：
    - 不写 `&`：`expected &{unknown}, found Statement`（泛型 `S` 推不出来，编译器**不会**提示缺引用）
    - 补上 `&`：`Statement: StatementBuilder is not satisfied`

    **正解**：原生 SQL 用 `query_one_raw` / `query_all_raw` / `execute_raw`（**按值**收 `Statement`）；
    只有 sea-query 构建器（`Query::select()` 那条链）才用不带 `_raw` 的、传 `&stmt`。
    坑源：1.x 教程写的是 `query_one(&self, stmt: Statement)`，照抄必踩（同踩坑 89：老结论要按版本重验）。

120. **⚠️ `sea-orm-cli migrate init` 默认 `-d ./migration`**
    在 `migration-identity/` 里跑它 → 生成 `migration-identity/migration/`，多套一层。
    最阴的地方：内层 crate 不被 `members = ["crates/*", "migration-*"]` 匹配 →
    **不是 workspace 成员 → 完全不参与编译**，`cargo check` 一声不响（踩坑 79 的变体）。
    - 判据：`cargo metadata --no-deps | jq '.workspace_members | length'` + `Checking` 数
    - 修法：要么 `-d <目标目录>`，要么只用 `cargo new` + 手写，**别两条命令都跑**

121. **⚠️ `migrate init` 生成的 features 模板全被注释 → 没有驱动**
    ```toml
    features = [ # "runtime-tokio-rustls",  # "sqlx-postgres" ]
    ```
    这是个空数组。`cargo check` 全绿（编译期不需要驱动），`cargo run` 一连库就挂。
    必须显式写 `["runtime-tokio-rustls", "sqlx-postgres"]` —— 踩坑 82 的又一个现场。

122. **⚠️ 缺 `.env` 不是警告，是退出**
    `env::var` 返回 `VarError::NotPresent`；现在启动配置助手会打印
    「启动失败：缺少环境变量 X」并退出（旧输出是 `Error: NotPresent`）。
    `dotenvy::dotenv().ok()` 只是「有就读，没有就跳过」，**不会创建文件**。
    - 判据：看退出码和最后一行输出，别看到 `Running target/debug/...` 就以为跑成了
    - 容器里没有 `.env` 是正常的，靠 compose 的 `environment:` 注入

123. **`docker compose exec postgres psql` 默认拿操作系统用户当 DB 角色**
    容器里是 root → `FATAL: role "root" does not exist`。
    两条修法：命令加 `-U runeshop`，或 compose 里设 `PGUSER: runeshop`。
    同理 `PGDATABASE`：改名 `POSTGRES_DB` 时必须一起改，否则裸 `psql` 会去找那个不存在的同名库。

124. **`POSTGRES_DB` 缺省 = `POSTGRES_USER`**
    entrypoint 里是 `file_env 'POSTGRES_DB' "$POSTGRES_USER"` —— 不写这行也会建一个**与用户名同名**的库，删不掉。
    所以只能改名字不能消灭它：叫 `runeshop_ops` 是为了让人一眼看出「这不是业务库」。
    （`postgres` 是集群内置维护库，`ensure_database` 连它也行；用 `runeshop_ops` 是为了让裸 `psql` 有个落点。）

125. **Zed 的 dockerfile 扩展会烧光 GitHub 未认证配额**
    `docker-language-server` 每次 LSP 启动都调一次 `latest_github_release`（**不缓存、失败就重试**），
    60 次/小时很快见底，然后满屏 `403 API rate limit exceeded`。它同时负责 compose 的补全和 schema 校验，
    所以「没有补全」和「那条 403」是同一件事。
    - **根治**：扩展第一步是 `worktree.which("docker-language-server")` —— 二进制放 PATH 就跳过全部下载逻辑
    - 网络不通时的旁路：`api.github.com` / `objects.githubusercontent.com` 通、`github.com:443` 不通的情况，
      直接用 `github.com/.../releases/download/...` 的地址下资产即可（不需要走 API）
    - 替代方案：compose 文件的权威校验是 `docker compose config`，补全只查 schema，`config` 还会查卷和变量
    - **同一招对 Proto 扩展也有效**（v0.3.4 的 `buf` LSP 同样先 `worktree.which("buf")` 再查 GitHub API）。
      `buf` 已装到 `~/.local/bin/buf`（v1.75.0，从 `github.com/bufbuild/buf/releases/latest/download/buf-Linux-x86_64`
      直下，46MB）。Arch 官方源 `extra/buf` 也有，但那要 sudo。**PATH 上有 buf → 不再触发 403**。
      ⚠️ 下载大文件容易被中断，用 `curl -L -C -` 续传，并核对 `content-length`（这次断了第一次，29MB / 46MB）

126. **⚠️ `sea-orm-cli migrate <sub>` 在我们这个 crate 上全部退化成「跑一遍 main」**
    它只会执行 `cargo run --manifest-path migration-identity/Cargo.toml -- <sub>`（实测 2.0.2）。
    而 `main.rs` 不解析参数，所以：

    | 命令 | 实际发生 |
    |---|---|
    | `migrate status` | 跑 `ensure_database` + `Migrator::up`，**不打印状态** |
    | `migrate down` | 同样跑 up，**不回滚** |
    | `migrate fresh` | 同样跑 up，**不删表重建** |

    不报错，也没有输出 —— 极容易误以为「已查看 / 已回滚」。
    - **根因**：我们没用 `sea_orm_migration::cli::run_cli`（要先 `ensure_database` 再迁移，`run_cli` 管不了前半段）
    - **口径**：迁移只有一条命令 `cargo run -p migration-identity`；回滚 = `DROP DATABASE`（§20）
    - `migrate generate` 不受影响（纯文件操作），可以放心用

127. **sea-orm-cli 不是数据库客户端**
    顶层只有 `generate` / `migrate` 两个子命令，**没有** `db` / `show` / 表结构查看。
    想看表和数据只能靠 SQL 客户端（本机已装 `psql` 18.6，直接连 `localhost:5432`，不必 `docker compose exec`）。
    想用 sea-orm 生态看结构，唯一的路是 `generate entity` —— 它从库里反读 schema 生成 Rust 文件。

128. **Valkey 客户端：fred → redis-rs（2026-11-15）**
    换的理由不是 fred 有 bug，是**要记住的东西太多**：`init()` vs `connect()` 的 await 语义、
    `Expiration::EX` 包一层、`set` 五个参数、每条命令都要标返回类型 —— 五条坑（69–73）
    只为了三个命令（`SET EX` / `GET` / `DEL`）。

    | | fred 10 | redis-rs 1.8 |
    |---|---|---|
    | `SET ... EX` | `set(k, v, Some(Expiration::EX(ttl)), None, false)` | `set_ex(k, v, ttl)` |
    | 连接 | `init().await`（易挂） | `get_connection_manager().await` |
    | 命令的 `self` | `&self` | **`&mut self`** → 每条命令前 `conn.clone()` |

    - **代价**：`&mut self` 要 clone 句柄。`ConnectionManager` 的 clone 只是 Arc +1，且自带**自动重连**
      （Valkey 重启后应用能自己恢复）
    - **scheme 变了**：redis-rs 只认 `redis://`，所以 `VALKEY_URL` 从 `valkey://` 改成 `redis://`
      （Valkey 和 Redis 走同一套 RESP 协议，前缀只是解析器的要求）
    - **依赖写法**：`redis = { version = "1.8", default-features = false, features = ["connection-manager", "tokio-comp"] }`
      —— 默认 features 带 acl/streams/geospatial/script/bloom，我们只用得上两个
    - ⚠️ crates.io 上已有 `2.0.0-rc`。`cargo add redis` 会给 1.8.x，**但别手写 `redis = "2"`**

129. **⚠️ tonic 0.14 把 prost 构建拆成了 `tonic-prost-build`（2026-11-16 实测）**
    - `tonic_build::configure()` 在 0.14 **不存在**。源码注释写得很直白：
      `// Prost functionality has been moved to tonic-prost-build`
    - 依赖写 `tonic-prost-build = "0.14.9"`，build.rs 里用 `tonic_prost_build::configure()`。
      `tonic-build` 0.14 只保留 Service codegen，不再负责 proto → Rust 生成。
    - `protoc-bin-vendored` 是**独立依赖**，不是 tonic-build 的 feature（旧文档这里写错过两次）。
      build.rs 里要先 `unsafe { std::env::set_var("PROTOC", protoc_bin_vendored::protoc_bin_path()?) }`。
      **unsafe 是 edition 2024 的要求**（`set_var` 在多线程下有 UB），build script 单线程，注释说明即可。
    - 路径层级：`crates/identity/` → 根目录是**两级**。写 `../proto/...` 会报
      `Could not make proto path relative`，正确是 `../../proto/identity.proto` + `&["../../proto"]`。
    - **proto 不需要手动编译**：build.rs 由 cargo 自动跑，`cargo:rerun-if-changed=../../proto/identity.proto`
      让改动后自动重新生成。生成物在 `target/debug/build/identity-*/out/identity.v1.rs`。
    - **tonic 0.14 的第三个 crate**：生成的代码里用 `tonic_prost::ProstCodec`，所以还要
      `tonic-prost = "0.14.9"` —— 只有 `tonic` + `prost` + `tonic-prost-build` 仍不够。
    - **编辑器报 `OUT_DIR not set` 是 rust-analyzer 的局限**：它展开 `env!("OUT_DIR")` 时没有
      build script 的环境。判据永远是 `cargo check`，不是编辑器的红线。

130. **⚠️ 邮件正文中文乱码：lettre 不会自动带 `Content-Type`（2026-12-02）**
    - 主题正常（header 走 RFC 2047），正文却是 `ä½ ...`。原始邮件只有
      `Content-Transfer-Encoding: base64`，没有 `Content-Type: text/plain; charset=utf-8`
    - Mailpit / 客户端只能按默认编码猜，UTF-8 被当成 Latin-1
    - 修法：`.header(ContentType::TEXT_PLAIN)`（`lettre::message::header::ContentType`）
    - 判据：`curl localhost:8025/api/v1/message/<id>/raw | head` 看头部有没有 charset

131. **⚠️ `SADD` 的返回值不代表「key 是新建的」（2026-12-02）**
    - 想在「首次失败」设 TTL，写成 `if added == 1 then EXPIRE` 是错的：
      `added` 表示「这个成员是新加的」，每加一个新账号都会把窗口续期，
      固定窗口变成滑动窗口
    - 正解：`if redis.call('TTL', KEYS[1]) == -1 then EXPIRE end`
    - 同类：`INCR` 用 `count == 1` 判断新 key 是对的；换命令时先确认返回值语义

132. **⚠️ 改密码接口是旧密码的猜解口，必须接同一套失败计数（2026-12-02）**
    - 只做 `verify_password` 不加锁：拿到有效 session 后可以无限试旧密码，
      登录的 5 次锁定完全绕过
    - 修法：`ensure_allowed` → 旧密码错 `record_failure` → 成功 `clear`；
      `client_ip` 继续从 gRPC metadata 传，IP 维度一起生效

133. **⚠️ 密码没有长度上限 = Argon2 DoS（2026-12-02）**
    - 原来只校验「至少 8 字符」，登录会对任意长度输入跑 Argon2
    - 修法：`MAX_PASSWORD_CHARS = 128`；设置类接口超长 → 1003，
      登录超长直接 1001（不跑 Argon2，不暴露规则）

134. **⚠️ 改密码的 UPDATE 要带 `WHERE password_hash = 旧哈希`（2026-12-02）**
    - 两个并发请求都验过旧密码时，无条件 UPDATE 会让后写的覆盖先写的，
      两个请求都返回成功，用户不知道哪个密码有效
    - 条件更新 0 行 → `1006`；只有赢家生效
    - 和 approve 的 `WHERE status='pending'` 同一个套路：把判定写进 UPDATE

135. **⚠️ 重发邀请必须让旧 token 失效（2026-12-02）**
    - 只发新 token、不处理旧的：每封邮件都是一把有效钥匙，旧邮件被找回仍能设密
    - 修法：`setup_version:{merchant_id}` 版本 +1，token 值带版本号；
      旧 token 版本对不上即失效
    - 和 `session_version` 踢全端、改密码并发条件更新是同一类思路：
      **把「这是不是最新」写进数据，而不是靠事后清理**

---

136. **⚠️ 审计表按月分区：主键必须包含 `created_at`（2026-12-02）**
    - PG 对分区表的唯一约束要求包含分区键，所以是 `PRIMARY KEY (id, created_at)`，
      不能只 `PRIMARY KEY (id)`
    - 保留期用 `DROP TABLE <分区>`（瞬时、不产生 dead tuple），不要对大表做 `DELETE`
    - 分区维护要拿 `pg_advisory_xact_lock`；多副本启动时只让一个执行 DDL

---

137. **⚠️ Outbox 事件必须和业务写在同一事务（2026-12-06）**
    - 先 `UPDATE shops` 再 `XADD`：数据库成功、Redis 失败 → 事件永久丢失；
      Redis 成功、数据库回滚 → 幽灵事件
    - 修法：`UPDATE shops + INSERT outbox_events` 在同一个数据库事务；
      后台发布任务读 `published_at IS NULL` 的行，`XADD` 成功后再标记
    - 至少一次投递；消费者用 `event_seq` + 条件 UPSERT 保证幂等

138. **⚠️ `XREADGROUP ... BLOCK` 会和 redis-rs 响应超时打架（2026-12-06）**
    - `ConnectionManager` 有默认响应超时；`BLOCK` 时间不小于它时，每次空轮询都报 `timed out`
    - 本项目改为不 `BLOCK`，每 500ms 轮询；要长轮询就同步调大响应超时

139. **⚠️ `XAUTOCLAIM` 的回复没有投递次数（2026-12-06）**
    - `StreamAutoClaimReply.claimed` 里的 `StreamId.delivered_count` 是 `None`，
      不能拿它判断死信
    - 修法：`XPENDING <key> <group> - + <count>` 拿 `times_delivered`，
      再 `XCLAIM` 取消息内容；达到上限写死信并 `XACK`

140. **⚠️ `XACK` 不删消息（2026-12-06）**
    - `XACK` 只从消费者组的 pending 列表划掉，消息仍在 stream 里
    - 清理由 `XDEL` / `XTRIM` / `XADD MAXLEN` 负责；死信 stream 也需要单独清理
