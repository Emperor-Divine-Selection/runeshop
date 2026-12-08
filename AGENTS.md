# runeshop

基于 Rust 的电商项目（**学习项目**，主要目的是**学透服务间通信**）。

> ## 📌 这份文档的定位
>
> 它是**规格书 + 踩坑清单**，不是「项目说明书」：描述**要建成什么样**，不是**现在长什么样**。
>
> **组织方式是一根竖线**：§2 的拓扑 → §4 认证 → §5 信封 → §9 中间件 → §10 八步 → §11 表归属，
> 一路从浏览器切到数据库。进度也按这根线推进（§10 定第一刀，§16 排后续刀），
> 不按「技术栈」「模块」横着铺。找一个决策点时，先问「它在这根线的哪一层」。
>
> **章节号与《定稿总表》1–15 一一对应**，所以总表里那句「以 `AGENTS.md` 第十一节为准」指的就是 §11。
> 总表与本文件冲突时，以总表 + 本文 §11 为准（本文是总表的展开，不是第二个真相）。
> 看不懂缩写时，先翻下面的「术语表」。

---

## 术语表（看不懂缩写时先翻这里）

用一句话解释，不追求教科书定义。正文里第一次出现时也会尽量补一句。

| 类别 | 词 | 人话 |
|---|---|---|
| 基础设施 | **S3** | 亚马逊定的一套「存文件」接口；别家可以照着实现。 |
| 基础设施 | **Garage** | 我们本地跑的文件仓库，按 S3 那套接口说话。 |
| 基础设施 | **bucket** | 仓库里的一个抽屉；我们只有一个，叫 `media`。 |
| 基础设施 | **object key** | 文件在抽屉里的路径，比如 `avatars/customer/{user_id}/{uuid}.png`；数据库只存这个路径，不存图片本身。 |
| 基础设施 | **EXIF** | 照片里附带的拍摄信息（GPS、设备型号）；重新编码会丢掉它。 |
| 基础设施 | **Valkey** | 一个存在内存里的小仓库，按「键 → 值」查数据；本项目用它放登录凭证和事件流。 |
| 基础设施 | **PostgreSQL / PG** | 我们用的数据库；一个实例里跑三个库。 |
| 基础设施 | **migration** | 数据库结构变更脚本；建库、建表、加列都靠它。 |
| 基础设施 | **partition** | 把一张大表按月切成小表；删旧数据时直接扔整块，不用一行行删。 |
| 服务通信 | **gRPC** | 后端服务之间打电话的方式；浏览器不直接打，只有 gateway 打。 |
| 服务通信 | **HTTP** | 浏览器和服务器说话的方式；本项目只有 gateway 对外说 HTTP。 |
| 服务通信 | **JSON** | 一种文本数据格式，长成 `{ "键": "值" }`；接口请求和响应都用它。 |
| 服务通信 | **REST** | 用 URL 表示资源、用 GET / POST 表示动作的接口风格。 |
| 服务通信 | **proto** | 服务之间的合同：有哪些方法、参数和返回值长什么样。 |
| 服务通信 | **protobuf** | proto 合同对应的二进制编码；比 JSON 小，机器读得快。 |
| 服务通信 | **tonic** | Rust 里实现 gRPC 的库；proto 是合同，tonic 按合同生成代码。 |
| 服务通信 | **BFF / gateway** | 前端的唯一入口：先验登录，再把请求转给内部服务。BFF = Backend for Frontend。 |
| 服务通信 | **中间件** | 请求进入具体处理函数前先经过的一层检查；本项目用它验登录、查权限。 |
| 服务通信 | **DTO** | 专门给接口用的数据形状；不直接把数据库表丢给前端。 |
| 服务通信 | **entity** | 数据库表在 Rust 里的对应结构。 |
| 接口 | **信封** | 所有接口响应共用的外壳：`code` / `message` / `data` / `meta` / `trace_id`。 |
| 认证 | **激活** | 商户通过邀请邮件设置登录密码，账号从「不能登录」变成「能登录」。 |
| 认证 | **待审 / pending** | 商户提交了申请，运营还没点通过或拒绝。 |
| 认证 | **session** | 服务端记的「谁登录了」；浏览器只拿一串 token。 |
| 认证 | **token** | 登录凭证那串随机字符；本项目放在 httpOnly Cookie 里。 |
| 认证 | **Cookie** | 浏览器自动携带的小纸条；httpOnly 表示 JS 读不到。 |
| 认证 | **TTL** | 有效期；到点自动删除。 |
| 认证 | **JWT** | 一种把登录信息直接写进凭证里的做法；本项目不用它，用服务端 session。 |
| 认证 | **RBAC** | 按角色发权限：权限 → 组 → 人。 |
| 认证 | **Argon2** | 把密码搅成一串无法还原的字符的算法；数据库只存结果，不存明文。 |
| 数据库 | **事务** | 一组数据库操作，要么全成功，要么全回滚。 |
| 数据库 | **幂等** | 同一个操作做多次，结果和做一次一样。 |
| 数据库 | **schema** | 一个数据库里的命名空间，可以放一组表；本项目刻意不用它分服务，改用三个独立数据库。 |
| 数据库 | **UUID v7** | 带时间前缀的随机编号，用来当主键；比自增数字难猜，也比纯随机好排序。 |
| 数据 | **归一化** | 把输入统一成同一种写法，比如去掉首尾空格、用户名转小写。 |
| 安全 | **IDOR** | 越权：改个 id 就能看别人的数据。 |
| 安全 | **CSRF** | 冒用你的登录态，替你发请求。 |
| 安全 | **XSS** | 往页面里塞脚本，偷你的数据。 |
| 安全 | **SVG** | 一种用文字描述图形的图片格式，里面可以藏脚本；头像上传直接拒绝。 |
| 安全 | **TOCTOU** | 先查后写之间状态变了：检查时还在，写的时候没了。 |
| 安全 | **fail-open** | 出故障时选择放行，不阻断主流程；代价是可能少拦一次。 |
| 体验 | **降级** | 依赖挂了时返回「未知 / 旧数据」，而不是整个报错。 |
| 前端 | **SSR** | 服务端渲染；页面在服务器先拼好再发给浏览器。 |
| 前端 | **CDN** | 把图片缓存到离用户近的服务器；本项目暂时不上。 |

---

## 0. 当前状态（2026-12-06，先读这段）

**能用了**

- 三端认证：customer / merchant / operator 的 login / me / logout；Cookie 按端拆分
- 商户入驻后端闭环：提交 → 审核 → 邀请邮件 → 设密 → 登录；可重发邀请
- 账号：nickname、改密码（踢全端）、登录失败计数（账号 5 次 / IP 20 个不同账号 / 15 分钟 → 1007）
- 登录审计（成功 / 失败）：`login_audits` 按月分区，保留 6 个月
- 媒体基础设施：Garage 对象存储 + `crates/media`（图片处理 / 上传 / 删除 / 公开 URL）
- 三端头像：上传 / 替换 / 删除；`/me` 返回 `avatar_url`
- catalog 完整商品域：类目、品牌、SPU、图集、规格、SKU、价格、参数（12 张表）
- 商品创建：`POST /merchant/products` + `POST /merchant/products/images`（图片 / SKU / 参数一个事务）
- 商品编辑：名称 / 副标题 / 描述 / 品牌 / 参数整体替换；商品图整体替换
- SKU 管理：新增 / 改编码和状态 / 单独改价 / 删除；规格组合创建后不可变，至少保留一个
- 商品归档 / 恢复：`archived_at` 软删除；归档商品禁止编辑 / 上下架 / SKU 操作
- 商品上下架：`POST /merchant/products/{id}/publish|off-shelf`（幂等，上架前重新校验）
- 商家端商品读：`GET /merchant/products`、`GET /merchant/products/{id}`（含归档筛选）
- 店铺资料：`GET/PATCH /merchant/shop` + `POST /merchant/shop/logo`（简介 / logo）
- 顾客端商品读：`GET /products`、`GET /products/{id}`（只返回 on_sale，含店铺名聚合）
- 店铺可见性投影：outbox → Redis Streams → catalog `shop_visibility` → 公开列表过滤
- 异步可靠性：发布重试、消费者 pending 接管、死信 stream
- 运营端字典：类目 / 品牌 / 规格组 / 规格值 / 类目参数 / 参数选项
- 商家端字典读取：类目树 / 参数 / 品牌 / 规格组
- 列表搜索：入驻申请 / 商户 / 店铺 / 商品 / 员工（关键字大小写不敏感）
- 限流与安全头：全局 120/min、敏感 20/min、上传 10/min；CSRF 兜底 + `nosniff` / `no-referrer` / 认证响应 `no-store`
- 内部 gRPC：`x-service-token` 共享令牌；gateway 客户端自动注入，identity / catalog 服务端校验
- identity 更新：7 张表 `updated_at` 触发器 + `outbox_events`
- operator 前端（NSH）：登录 / 入驻审核 / 商户 / 店铺 / 商品字典 / 类目参数 / 商品监管 / 角色组 / 运营账号 / 审计；`nsh check` + 57 个 web 测试
- merchant 前端（NSH）：认证 / 店铺资料 / 商品全链路 / 员工 / 角色组；审计进行中
- 基础设施：PG 17 + Valkey 8 + Mailpit + Garage；gRPC reflection；日志默认过滤 sqlx

**还不能用**

- order：库存、下单、取消、支付
- 店铺可见性投影对账（identity 全量重建）
- storefront

**下一步**：运营端 / 商家端整体手工验收，之后库存 + 读聚合；投影对账作为异步收尾。

### 0.1 时间线（只记改口径的节点）

| 日期 | 发生了什么 |
|---|---|
| 11-10 | 旧单体重构，后端 curl 全链路通过 |
| 11-11 | 决定推倒重来，按分布式架构从零写 |
| 11-12 | 定稿：三库 `*_db`、`order` 取代 `merchant`、Session+Valkey、信封 `code:0` |
| 11-13 | 骨架落地；建库改由 migration 二进制负责 |
| 11-21 ~ 12-02 | customers 八步、三端认证、入驻审核/激活/邮件、登录防护、nickname、改密码、重发邀请 |
| 12-03 | Garage 对象存储 + `crates/media`（图片处理 / 上传 / 删除）；网关错误出口和启动错误改人话 |
| 12-04 | 三端头像上传 / 删除 + `/me` `avatar_url`；curl 验证顾客 / 商户 / 运营 |
| 12-04 | catalog：`products` 表 + `CreateProduct` gRPC + `POST /merchant/products`（owner 验证） |
| 12-04 | 商品封面上传：`POST /merchant/products/cover` + 创建商品带 `cover_image_key` |
| 12-05 | catalog 完整商品域：12 张表、entity、完整创建、上下架、商家端读、顾客端读 |
| 12-05 | identity：`set_updated_at` 函数 + 7 张表触发器 |
| 12-06 | outbox + Redis Streams + `shop_visibility` 投影 + 公开列表过滤 + 重试/死信 |
| 12-06 | 运营端字典管理（类目 / 品牌 / 规格 / 参数）+ 商家端字典读取 |

- 旧单体实现存档在 tag `legacy-monolith-20261111`（`5e6132e`）：
  `git fetch origin tag legacy-monolith-20261111 && git switch --detach legacy-monolith-20261111`
- 历史骨架 / 旧结构细节已过时；目录看 §13，纪律看 §19、§20

### 0.2 五件别做的事

| ❌ 别做 | 为什么 |
|---|---|
| 别去「修」三个前端 | 它们连不上后端是**预期**的（旧后端删了、新的还没写）。等对应刀再动 |
| 别重新用「一个库三个 schema」 | 跨 schema JOIN / 枚举要同 schema / 全限定列类型 / `search_path` —— 三条独立库全免 |
| 别一次写完八步再编译 | proto + tonic-build 一层套一层，错误互相掩盖；每加一层 `cargo check`（踩坑 118） |
| 别把旧项目的 `store/service/handler` 照搬 | 旧结构是一个进程内的分层；现在每个服务一套，跨服务走 gRPC |
| 别把 token 放进 `localStorage` | 定稿是 httpOnly Cookie（§4.2）；localStorage 会被 XSS 偷，SSR 也读不到（踩坑 104） |

### 0.3 五条最容易犯的错

1. `?` 转错误 + `Ok()` 补壳**缺一不可**（踩坑 54）
2. 事务里只能传 `&txn`，传 `&db` 编译能过但**回滚失效**（踩坑 100）
3. 归一化（trim / lowercase）必须在**所有入口**统一做（踩坑 61/62/86）
4. `cargo check` 全绿 **≠ 逻辑对**，更 **≠ 能跑**（踩坑 82）
5. 前端给 Naive 组件设尺寸 / 背景，用 `style` / `content-style`；Tailwind 类会被组件 CSS-in-JS 盖掉

## 1. 部署形态：一个 PG 17 实例，三个 database

```
postgres:5432
├── identity_db   账号（customers / merchants / operators）+ session 之外的身份数据
├── catalog_db    商品
└── order_db      订单 + 库存
```

规则：

- 库由 **migration 二进制**建：`ensure_database` 连维护库 `runeshop_ops`（即 `POSTGRES_DB`），
  `SELECT 1 FROM pg_database` 后按需 `CREATE DATABASE` → **建库和建表是同一次部署步骤**（见 §1.2）
- 不走 `docker-entrypoint-initdb.d`：那条路只在数据目录为空时执行一次，加库 / 改库名必须 `down -v`，等于删数据
- **migration 既建库也建表** —— 旧口径「migration 只建表不建库」已于 11-13 作废
- **没有跨库 JOIN、没有跨库外键、一个事务只在一个 database 内**
- 隔离的是**数据**，不是故障：WAL、共享缓冲区、进程都是实例级共享

> 和「一个库三个 schema」的差别只有一条，但值钱：**PG 不能跨库查询**，边界是物理的；
> schema 的边界只能靠自觉（PG role 才拦得住）。

### 1.1 本地容器（docker compose）

| 服务 | 镜像 | 端口 | 说明 |
|---|---|---|---|
| postgres | `postgres:17-alpine` | 5432 | 用户/密码 `runeshop` / `runeshop`；`POSTGRES_DB=runeshop_ops` 是**维护库**，三个业务库由 migration 建 |
| valkey | `valkey/valkey:8-alpine` | 6379 | session 存储（以后做队列也用它），无密码（仅本地） |
| mailpit | `ghcr.io/axllent/mailpit:latest` | 1025 / 8025 | 开发期邮件：SMTP + Web UI |
| garage | `dxflrs/garage:v2.5.0` | 3900 / 3902 / 3903 | 媒体对象存储（S3）；bucket `media`，见 §11.6 |

```yaml
# docker-compose.yml 里决定「怎么连」的几行
environment:
  POSTGRES_USER: runeshop
  POSTGRES_PASSWORD: runeshop
  POSTGRES_DB: runeshop_ops   # 维护库，不是业务库
  PGDATABASE: runeshop_ops    # psql 不带 -d 时落这里
  PGUSER: runeshop            # psql 不带 -U 时不会去找 root（踩坑 123）
```

`runeshop_ops` 这名字是刻意的：镜像在 `POSTGRES_DB` 缺省时会建一个**与用户名同名**的库
（`file_env 'POSTGRES_DB' "$POSTGRES_USER"`），叫 `runeshop` 的话看起来像业务主库，实际是管理落脚点。

### 1.2 建库 + 建表 = 一次部署步骤

```
① postgres 启动                → entrypoint 建 POSTGRES_DB=runeshop_ops（仅空卷）
② migration 二进制（本地 cargo run / 容器里 migrate 服务）
     ensure_database           → CREATE DATABASE identity_db
     Migrator::up              → CREATE TABLE customers ...
③ identity / catalog / order 启动
```

- **幂等**：`SELECT 1 FROM pg_database` + `seaql_migrations` 双重保证，每次部署都能重跑
- **顺序**：部署时用 `depends_on: migrate: { condition: service_completed_successfully }` 把 ② ③ 隔开
- **禁止**应用启动时自动跑迁移：多副本会并发抢同一批 pending 迁移，sea-orm 不加锁
- **权限**：`CREATE DATABASE` 要 `CREATEDB`（本地 `runeshop` 是超级用户，生产需单独授）

> Garage 已加回（见 §11.6）；Jaeger 仍不装（见 §12 的「明确不装」）。

---

## 2. 服务拓扑与端口

| 服务 | 对外 | gRPC | HTTP | 谁连它 |
|---|---|---|---|---|
| gateway（BFF） | ✅ 公网 | — | **8080** 业务 + `/healthz` | 浏览器、Nuxt SSR |
| identity | ❌ 内网 | 50051 | 8081 只有 `/healthz` | gateway、catalog、order |
| catalog | ❌ 内网 | 50052 | 8082 只有 `/healthz` | gateway、order |
| order | ❌ 内网 | 50053 | 8083 只有 `/healthz` | gateway |

> 一句话：gRPC 是后端服务之间的内部电话；浏览器只说 HTTP，gateway 负责转接。

**关键约束**

1. 内部服务**不映射端口到宿主机**，公网不可达 —— 靠网络层切断；
   另有 `x-service-token` 共享令牌兜底（gateway 注入，identity / catalog 校验）
2. 内部服务里的 axum **只挂 `/healthz`**，不挂业务路由。业务全走 gRPC
3. JSON / REST 语义**只存在于 gateway 这一层**

**开发期例外**：四个服务都在宿主机 `cargo run`（不写 Dockerfile，理由见 §12 末尾），
所以本地四组端口都在 localhost。「不对外」这条在**部署时**兑现：容器化只 publish 8080。

前端端口：`operator` `5173`（Caddy 同源代理；NSH dev 在 `8790`）、merchant `5174`、storefront `5175`。

---

## 3. BFF：Rust axum gateway（不是 Nuxt Nitro）

> BFF = Backend for Frontend，前端的专属后端；它不是业务服务，只做验身份和转接。

```
浏览器 ──Cookie(httpOnly)──> gateway(axum :8080) ──gRPC──> identity / catalog / order
                                     │
                                  Valkey 不碰
```

- gateway 是 **Rust axum**，不是把 BFF 塞进 Nuxt 的 Nitro
- gateway **不读 Valkey**：session key 的格式与 TTL 只归 identity 所有（改了不用通知第二个人）
- 后端服务**只认 token 字符串**，不认识 Cookie 这个概念 —— Cookie 是 gateway 的方言

**为什么不让前端直连多个服务**：前端一旦知道「后端有几个服务」，加服务 / 换协议 / 换路由
都会传到前端。BFF 是这条防线的唯一实现点，代价是 gateway 承担 REST DTO ↔ protobuf 翻译
（那是 BFF 的本职，不是脏活）。

---

## 4. 认证链路

### 4.1 三个词不在同一层

- **Session / Token** = 凭据本身是什么
- **Cookie** = 凭据放在哪、怎么传
- 本项目 = **Cookie + Token**：浏览器带 Cookie → gateway 取出 token 调 `ValidateSession` → identity 查 Valkey

### 4.2 Cookie 属性（写死）

> Cookie 是浏览器自动携带的小纸条；`HttpOnly` 表示 JS 看不见它，`SameSite` 决定跨站时带不带。

```
Set-Cookie: session_customer={token}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=86400
```

**三个端三个名字**（2026-11-23 拆）：

| 端 | Cookie 名 |
|---|---|
| 顾客 | `session_customer` |
| 商户 | `session_merchant` |
| 运营 | `session_operator` |

理由：**浏览器不按端口隔离 Cookie**（踩坑 105）—— 三个前端都在 localhost，
共用一个 `session` 会互相覆盖。gateway 的中间件按路由要求的角色选对应的名字。

| 属性 | 作用 | 不许改的理由 |
|---|---|---|
| `HttpOnly` | JS 读不到 | 防 XSS 偷 token |
| `SameSite=Lax` | 跨站 POST 带不上 Cookie | **CSRF 的主防线** |
| `Path=/` | 全站共享 | 少了它只有 `/` 能带 |
| `Max-Age=86400` | 与 Valkey TTL 对齐 | 两处不一致 = 「cookie 还在但服务端已失效」 |

`Strict` 让从外部链接点进来时也丢登录态，太严，不用。

### 4.3 CSRF 三条

1. **`SameSite=Lax` 是主防线**（现代浏览器默认值）
2. **禁止用 GET 做状态变更** —— Lax 允许顶层 GET 导航带 Cookie，所以 `GET /delete?id=1` 是自毁
3. **Origin / Referer 校验已落地**（`gateway/src/middleware/security.rs`）：
   - `Sec-Fetch-Site: cross-site` 直接 403
   - 有 `Origin` / `Referer`：必须与 `Host`（优先 `X-Forwarded-Host`）一致
   - 两者都没有：带 `session_*` Cookie 的写请求拒绝；无 Cookie 的公开 JSON / curl 放行
   - 调试带 Cookie 的写请求时记得加 `Origin: http://localhost:8080`（或对应前端 origin）

只有当 `SameSite=None` 时才必须补 CSRF token —— **本项目不要退到 `None`**。

### 4.4 session 存储

```
SET session:{token} "{role}:{id}:{version}" EX 86400
INCR session_version:{role}:{id}          # 无 TTL
```

- 只存 `role:id:version`（如 `customer:0199...:0`），**不存资料**
- 理由：session 是「你是谁」的**凭证缓存**，不是「你的资料」缓存
- `/customer/auth/me` 每次查库拿资料
- **改密码 / 踢全端**：`INCR session_version` → 该账号所有旧 token 的版本对不上，立即失效；
  不需要扫描 `session:*`，旧 key 等 TTL 自然过期
- 版本 key **不能设 TTL**：过期归零会让旧 token 复活
- 登出 = `DEL session:{token}`；旧格式（`role:id`，没有版本）一律视为无效
- token 用 **32 字节 CSPRNG**（`rand` / `getrandom`），base64url 编码；**不要**用 UUID 当凭据

> **为什么放弃内部 JWT**：JWT 零网络调用很好，但代价是吊销有延迟、要处理 `exp`/`nbf` 时钟偏移、
> 密钥轮换要有预案。本项目每个受保护请求反正要多一跳 —— 干脆让 identity 当唯一真相，
> 拿「多一跳」换「没有过期窗口」。**5 秒本地缓存**留作以后的优化，现在不做。

### 4.5 登录审计（成功 / 失败，2026-12-02 初版 / 2026-12-08 补失败）

- 表 `login_audits`（identity_db），按月 `RANGE (created_at)` 分区；
  主键 `(id, created_at)` —— PG 要求唯一约束包含分区键
- 字段：`outcome`（success / failure）、`failure_reason`、`role / user_id / username /
  ip / user_agent`
- 成功：session 写完后插入一行
- 失败：`user_id` 可空（未知账号）；`failure_reason`：
  `unknown_user` / `wrong_password` / `unactivated` / `account_frozen` /
  `account_disabled` / `shop_frozen` / `password_too_long`
- 失败审计是 best-effort：写库失败只记日志，不改变登录响应
- IP / User-Agent 从 gateway 的 `x-client-ip` / `x-user-agent` metadata 来
- 保留 6 个月：identity 启动时 + 每 24h 调 `ensure_partitions`
  · 建「本月 + 下两个月」分区
  · `DROP TABLE` 超过保留期的整月分区（不要大表 DELETE）
  · `pg_advisory_xact_lock` 保证多副本只让一个执行 DDL

---

## 5. 统一响应信封

```json
{
  "code": 0,
  "message": "ok",
  "data": {},
  "meta": {},
  "trace_id": "..."
}
```

**成功失败同一个壳。**

| 字段 | 规则 |
|---|---|
| `code` | `0` 成功；非 `0` 业务失败。数字业务码，**不映射 HTTP status**：业务失败统一 HTTP 200，传输失败才用 4xx/5xx（§6） |
| `message` | 给人看的文案，可改。前端**不得**依赖它做分支 |
| `data` | 成功放资源；**失败恒为 `null`**；列表为空返 `[]` |
| `meta` | **没有元数据时返 `{}`**，不返 `null`，不许省略字段 |
| `trace_id` | 跨服务定位全靠这一个串 |

- 不加 `success` 字段
- **不用 `204`** —— 信封带不了 body，登出返 `200 + code:0`
- **HTTP status 只表示传输层**：业务处理完成（无论成败）都是 `200`，结果看 `code`；
  `4xx / 5xx` 只在请求本身坏了、服务不可用、超时的时候出现（§6）
- 分页信息进 `meta`：`{total, page, page_size}`，`data` 只放资源
- 金额用**整数分**（`1999` = 19.99 元）
- 时间 **RFC3339 UTC**
- ID 用 **UUID v7**

### 5.1 为什么 `meta` 不能是 `null`

**同一个字段的类型必须恒定。**

- `data` 是**名词**：有没有东西给你，没有就是 `null`，这个信息有意义
- `meta` 是**形容词**：关于这次响应的附注，可以没内容，但不能不在场

三种错法：`meta: null`（前端处处判空）、省略 `meta` 字段（TS 只能写 `meta?:`，全项目 `?.`）、空列表返 `null`。

### 5.2 骨架

```rust
#[derive(Serialize, Default)]
pub struct Meta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
}

#[derive(Serialize)]
pub struct ApiResponse<T> {
    pub code: i32,
    pub message: String,
    pub data: Option<T>,
    pub meta: Meta,        // 不是 Option<Meta>
    pub trace_id: String,
}
```

```ts
type Meta = { total?: number; page?: number; page_size?: number }
type Api<T> = { code: number; message: string; data: T | null; meta: Meta; trace_id: string }
```

放 `crates/common/src/response.rs` —— **只有 gateway 序列化它**，内部服务走 protobuf 不碰这个壳。

---

## 6. 业务码（auth 域）

判据：**每一个对外 code，都必须对应一个不同的客户端动作。没有动作差异的码，是噪音。**

```
0     成功
1001  凭证错误          → 留在登录页，清空密码框
1002  未登录 / 登录失效  → 跳登录页
1003  参数不合法        → 表单标红
1004  已被占用          → 表单标红并提示更换
1005  无权限            → 显示「没有这个操作的权限」/ 隐藏入口
1006  状态已变更        → 刷新列表，看最新状态
1007  尝试次数过多      → 等待锁定窗口结束再试（显示倒计时 / 禁用按钮）
1008  需要改初始密码    → 跳改密页；只允许 /me、改密、登出
5000  服务不可用 / 内部错误 → 通用错误提示
```

**登录失败计数（2026-12-01）**：三端共用同一套逻辑，key 按端隔离
（`login:fail:{role}:{username}`）。15 分钟窗口内失败 5 次 → `1007`；
成功登录清零；不存在用户同样计数（防枚举）。读 / 写 / 清计数失败都 fail-open
（只记日志），计数器是防滥用，不是授权。

**IP 维度（2026-12-01）**：数的是「同一个 IP 失败过的**不同账号数**」
（`login:seen:ip:{ip}`，SET），15 分钟内 ≥ 20 → `1007`。
不数失败次数，避免误伤 NAT 后面各自登录的用户；**登录成功不清 IP 集合**
（否则一个正常账号就能把 IP 计数洗掉）。IP 来自 gateway 的 `x-client-ip`
metadata；只有 TCP 对端是回环时才信 `X-Forwarded-For`，公网直连只认对端地址。

- `token 缺失` / `token 无效` / `token 过期` **合并为 1002**（前端动作相同）
- **对内要清楚，对外要克制**：`StoreError` / `ServiceError` 想分多细分多细（进日志），
  对外只暴露**能改变客户端行为**的（§14）

**业务状态与传输状态分开（2026-11-22）**：

- 业务失败（上面这些非 0 码）→ **HTTP 200** + 信封里的 `code` / `message`
- 传输层失败 → 真实 HTTP status + 信封里 `code: 5000`

| gRPC `Status` | HTTP |
|---|---|
| `InvalidArgument` | 400 |
| `Unauthenticated` | 401 |
| `PermissionDenied` | 403 |
| `NotFound` | 404 |
| `AlreadyExists` | 409 |
| `ResourceExhausted` | 429 |
| `Unavailable` | 503 |
| `DeadlineExceeded` | 504 |
| 其它 | 500 |

业务码**不是** HTTP status 的复读：1001 和 1002 都是 `200`，区别在 body 里。

---

## 7. 认证四个接口

统一：JSON、UUID v7、RFC3339 UTC、信封见 §5。

### POST /customer/auth/register

```json
{ "username": "alice", "email": "a@b.com", "password": "********" }
```

- 用户名 3–32 位字母数字下划线；密码 ≥8（`chars().count()`，踩坑 63）
- `201 + code:0` → `{id, username, email}`
- `200 + code 1004` 重名 / `200 + code 1003` 不合法（HTTP 都是 200）
- **注册不自动登录** —— 注册和登录各干一件事，出问题能分清是哪一步
- 归一化 `trim()` + `to_lowercase()`：**写和读都要做，且必须一模一样**（踩坑 62/86）

### POST /customer/auth/login

```json
{ "code": 0, "message": "ok", "data": null, "meta": {}, "trace_id": "..." }
```

- **`token` 只出现在 `Set-Cookie` 里，绝不进 body** —— 进了 body，JS 就能读，httpOnly 白设（§4.2）
- 成功只回 `code: 0`：凭据在 Cookie 里，**用户信息一律由 `/customer/auth/me` 提供**
  （唯一入口，避免同一个状态两个来源；也顺手删掉了 `expires_in` —— 客户端不持有 token，
  什么时候失效由浏览器的 `Max-Age` 管，返回它前端也没有动作可做）
- `200 + code 1001` 时**用户名不存在与密码错误返回完全相同的响应**（否则等于送攻击者一个用户枚举接口，踩坑 51）
- `Set-Cookie` 四个属性一个不能少（§4.2）；`Max-Age` 与 identity 的 Valkey TTL **同源**，
  都读 `SESSION_TTL_SECONDS`

### GET /customer/auth/me

- `200 + code:0` → `{id, username, email, role, nickname}`
- `nickname` 空串 = 未设置，前端回退显示 `username`
- 无 / 坏 / 过期 token → `200 + code 1002`
- **未登录不再是 HTTP 401**：传输层没出错，只是业务上「你没登录」——
  前端按 `code === 1002` 跳登录页（§6）

### POST /customer/auth/logout

- `200 + code:0`（**不是 204**）
- **幂等**：token 有效无效都成功
- 同时 `Set-Cookie: session_customer=; Max-Age=0`
- **identity 不可用时也返回 200 + 清 Cookie**：`DEL` 是尽力而为，失败只记日志。
  理由：用户必须能登出；`DEL` 失败时 session 活到 TTL，但客户端已丢弃 Cookie，
  只剩被偷的 token 才有风险

### 商户端接口（2026-11-23 补）

| 接口 | 成功 | 失败 |
|---|---|---|
| `POST /merchant/auth/login` | `200 + code:0` + `session_merchant` Cookie | `200 + code 1001`（密码错 / 未激活）、`200 + code 1002`（账号或店铺冻结） |
| `GET /merchant/auth/me` | `200 + {id, username, email, role, nickname, shop_id, shop_name, permissions, must_change_password}` | `200 + 1002`（未登录 / 跨端） |
| `POST /merchant/auth/logout` | `200 + code:0`，清 `session_merchant` | —— |

`permissions`：owner 返回 `["*"]`（全部权限），staff 返回真实权限码。

### 运营端接口（2026-11-26 补）

| 接口 | 成功 | 失败 |
|---|---|---|
| `POST /operator/auth/login` | `200 + code:0` + `session_operator` Cookie | `200 + 1001`（密码错 / 未激活）、`200 + 1002`（账号停用） |
| `GET /operator/auth/me` | `200 + {id, username, email, role, nickname, permissions, must_change_password}` | `200 + 1002`（未登录 / 跨端） |
| `POST /operator/auth/logout` | `200 + code:0`，清 `session_operator` | —— |

`permissions`：super_admin 返回 `["*"]`，reviewer 返回真实权限码。
第一个超管由 bootstrap 创建（`BOOTSTRAP_ADMIN_*`，operators 非空则跳过）。

### 资料更新（2026-12-02 补）

| 接口 | 认证 | body | 成功 | 失败 |
|---|---|---|---|---|
| `PATCH /customer/auth/me` | customer | `{nickname}` | `data:{nickname}` | `1003` 长度 / 看不见的特殊符号 |
| `PATCH /merchant/auth/me` | merchant | 同上 | 同上 | `1002` 冻结 / `1003` |
| `PATCH /operator/auth/me` | operator | 同上 | 同上 | `1002` 停用 / `1003` |

- 空串 / 全空格 = 清空（写 NULL，返回 `""`）
- 昵称 2–32 字符（trim 后）；不唯一、不归一化大小写
- `user_id` 只从 token 取，body 里没有这个字段（§9.1）

改密码成功会清 Cookie，并通过 `session_version` 踢掉该账号所有 session（§4.4）。
旧密码错误**计入登录失败计数**（§6）：5 次后同样返回 `1007`，不能拿来当无限猜密码的口子。
直接建号时 `must_change_password = true`：未改密前，需要权限的接口返回 `1008`；
`/me`、改密码、登出仍可用。改密成功自动把标记清回 `false`。

| 接口 | 认证 | body | 成功 | 失败 |
|---|---|---|---|---|
| `POST /customer/auth/password` | customer | `{old_password,new_password}` | `200 + code:0` + 清 Cookie | `1001` 旧密码错 / `1003` 新密码不合法、与旧相同 / `1006` 并发改密 |
| `POST /merchant/auth/password` | merchant | 同上 | 同上 | `1002` 冻结 / `1001` / `1003` / `1006` |
| `POST /operator/auth/password` | operator | 同上 | 同上 | `1002` 停用 / `1001` / `1003` / `1006` |

并发改密用条件更新：`UPDATE ... WHERE password_hash = 旧哈希`，0 行受影响 → `1006`。

### 头像（2026-12-04 补）

| 接口 | 认证 | body | 成功 | 失败 |
|---|---|---|---|---|
| `POST /customer/auth/avatar` | customer | 原始图片字节，≤5 MB | `data:{avatar_url}` | `1002` 未登录 / `1003` 格式或大小 |
| `POST /merchant/auth/avatar` | merchant | 同上 | 同上 | `1002` 冻结/未登录 / `1003` |
| `POST /operator/auth/avatar` | operator | 同上 | 同上 | `1002` 停用/未登录 / `1003` |
| `DELETE /customer/auth/avatar` | customer | 无 | `data:null` | `1002` 未登录 |
| `DELETE /merchant/auth/avatar` | merchant | 无 | `data:null` | `1002` 冻结/未登录 |
| `DELETE /operator/auth/avatar` | operator | 无 | `data:null` | `1002` 停用/未登录 |

- 三端 `/me` 都多返回 `avatar_url`；空串 = 未设置
- 上传是**原始字节**，不是 multipart / JSON；不信任 `Content-Type`，以解码结果为准
- gateway 限制 5 MB 请求体；media 上传前再检查一次
- 上传顺序：新图 → 更新 DB → 删旧图；DB 更新失败删新图；旧图删除失败只记日志
- 删除顺序：先清 DB，再删对象；对象删除失败只记日志
- `user_id` 只从 token 取，body 里没有这个字段（§9.1）

### 入驻申请接口（2026-11-28 补）

| 接口 | 认证 | 成功 | 失败 |
|---|---|---|---|
| `POST /merchant/applications` | **公开**（申请人还没有账号） | `201 + {id}` | `1004` 正在审核的申请重复 / `1003` 参数 |
| `GET /operator/merchant-applications?status=&keyword=&page=&page_size=` | operator + `merchant_application.list` | `data: [...]` + `meta:{total,page,page_size}`；`keyword` 匹配店铺名 / 用户名 / 邮箱 | `1005` 无权限 / `1003` 状态值不正确 |
| `GET /operator/merchant-applications/{id}` | operator + `merchant_application.list` | `data:{申请单}`（字段同列表） | `1005` 无权限 / `1006` 申请不存在 |
| `POST /operator/merchant-applications/{id}/approve` | operator + `merchant_application.review` | `data:{merchant_id}` | `1006` 已处理 / `1004` 跨表重名 |
| `POST /operator/merchant-applications/{id}/reject` | operator + `merchant_application.review` | `data:null` | `1003` 原因为空 / `1006` 已处理 |
| `POST /merchant/auth/setup-password` | **公开**（token 是凭据） | `200 + code:0` | `1006` 链接失效/已用/已完成激活；`1003` 密码太短 |

- 列表查询：`?status=pending|approved|rejected&page=1&page_size=20`，空串 = 全部
- `reviewer_id` 只能由 gateway 从 token 填，请求体里没有这个字段（§9.1）
- 申请单状态用字符串出参（`pending` / `approved` / `rejected`），不把 proto 枚举号泄漏给前端
- 审批通过（**事务提交之后**）生成 `setup:{token} → merchant:{id}:{version}`，Valkey 7 天；
  设密时用 `GETDEL` 单次消费，写库再用 `WHERE password_hash IS NULL` 兜底；
  重发时 `setup_version + 1`，旧链接版本对不上即失效
- 设密顺序：**先校验密码、再消费 token** —— 弱密码不会把邀请链接烧掉
- 审批提交后**发邀请邮件**到申请邮箱，链接 `{MERCHANT_APP_URL}/setup?token=...`；
  发信失败只记日志，不影响审批。token 不再写日志

### 商户管理（2026-12-02 补）

| 接口 | 认证 | 成功 | 失败 |
|---|---|---|---|
| `GET /operator/merchants?status=active|frozen&keyword=&role=owner|staff&page=1&page_size=20` | operator + `merchant.view` | `data:[{id,username,email,shop_id,shop_name,role,status,created_at}]` + `meta`；`keyword` 匹配用户名 / 邮箱 / 昵称 / 店铺名 | `1003` 状态或角色值不正确 / `1005` 无权限 |
| `GET /operator/merchants/{id}` | operator + `merchant.view` | `data:{id,username,email,nickname,avatar_url,role_id,role_code,role_name,status,shop_id,shop_name,shop_logo_url,shop_description,must_change_password,created_at,updated_at}` | `1005` 无权限 / `1006` 商户不存在 |
| `GET /operator/merchants/unactivated?page=1&page_size=20` | operator + `merchant.view` | `data:[{id,shop_name,username,email,created_at}]` + `meta` | `1005` |
| `POST /operator/merchants/{id}/freeze` | operator + `merchant.freeze` | `data:{id,status:"frozen"}` | `1005` / `1006` 商户不存在 |
| `POST /operator/merchants/{id}/unfreeze` | operator + `merchant.unfreeze` | `data:{id,status:"active"}` | `1005` / `1006` 商户不存在 |
| `POST /operator/merchants/{id}/resend-invite` | operator + `merchant.invite.resend` | `200 + code:0` | `1006` 已完成激活/冻结/不存在；`5000` 邮件失败 |

- 全部商户列表：`status` 过滤 `active` / `frozen`，空串或缺省 = 全部；`role` 为 `owner` / `staff`
- `merchant.view` / `merchant.invite.resend` / `merchant.freeze` / `merchant.unfreeze` 目前只种给 super_admin 的 `*`；reviewer 还没有，访问会 `1005`
- 未激活列表只含 `password_hash IS NULL` 且 `status = 'active'` 的商户
- 重发：`setup_version + 1` → 旧链接全部失效 → 发新邮件；这次发信是主操作，
  失败返回 5000，不静默成功
- 冻结商户账号：`status = frozen`，踢旧 session；登录返回 `1002`；不影响整店和员工
- 解冻：`status = active`，可以重新登录
- 邀请邮件仍是商户入驻的唯一入口；员工 / 运营内部账号由上级直接创建

> 顺序纪律：**先算 token，再判状态，最后才写外部系统**。
> 反例见踩坑 78 —— 副作用写在判定之前，登录失败却在 Valkey 留了个 24h 的孤儿 token。

### 店铺管理（2026-12-04 补）

| 接口 | 认证 | 成功 | 失败 |
|---|---|---|---|
| `GET /operator/shops?status=active|frozen&keyword=&page=1&page_size=20` | operator + `shop.view` | `data:[{id,name,status,created_at,logo_url,description}]` + `meta`；`keyword` 匹配店名 / 简介 | `1003` 状态值不正确 / `1005` 无权限 |
| `GET /operator/shops/{id}` | operator + `shop.view` | `data:{id,name,status,created_at,owner_username,owner_email,merchant_count,logo_url,description}` | `1005` 无权限 / `1006` 店铺不存在 |
| `POST /operator/shops/{id}/freeze` | operator + `shop.freeze` | `data:{status:"frozen"}` | `1005` 无权限 / `1006` 店铺不存在 |
| `POST /operator/shops/{id}/unfreeze` | operator + `shop.unfreeze` | `data:{status:"active"}` | `1005` 无权限 / `1006` 店铺不存在 |

- 状态：`active` / `frozen`，空串或缺省 = 全部
- 分页规则和入驻申请列表一致：`page >= 1`，`page_size` 夹在 1–100
- `shop.view` / `shop.freeze` / `shop.unfreeze` 目前只种给 super_admin 的 `*`；reviewer 还没有，访问会 `1005`
- 店铺列表 / 详情返回 `logo_url`、`description`（空串 = 未设置）；logo 由商家后续上传
- 冻结后：商户登录 / `GetMerchant` 返回 `1002`；商品创建等权限路由通过 `GetMerchant` 一并被拦
- 头像、改密码等纯账号操作暂不检查店铺状态

### 审计查询（2026-12-06 补）

权限：`audit.view`（`assignable = true`，可以给审计组）。

| 接口 | 认证 | 成功 | 失败 |
|---|---|---|---|
| `GET /operator/audit-logs?action=&actor_id=&shop_id=&target_type=&target_id=&from=&to=&page=&page_size=` | operator + `audit.view` | 身份 / 权限 / 店铺审计（`identity_db.audit_logs`）：`data:[{id,scope,shop_id,actor_id,action,target_type,target_id,detail,ip,user_agent,created_at}]` + `meta` | `1002` / `1003` / `1005` |
| `GET /operator/catalog-audit-logs?action=&actor_id=&target_type=&target_id=&from=&to=&page=&page_size=` | operator + `audit.view` | 内容审计（`catalog_db.catalog_audit_logs`）：`data:[{id,actor_id,action,target_type,target_id,detail,ip,user_agent,created_at}]` + `meta` | `1002` / `1003` / `1005` |
| `GET /merchant/audit-logs?action=&actor_id=&target_type=&target_id=&from=&to=&page=&page_size=` | merchant + `audit.view` | 同上，只含本店 | `1002` / `1003` / `1005` |

- 运营审计只返回 `scope = operator`；商户审计只返回 `scope = merchant AND shop_id = 当前店`
- 内容审计在 `catalog_db`，与字典写操作**同一事务**；身份审计在 `identity_db`
- 两份审计不跨库合并：运营页分两个入口查看（聚合查询以后需要再做）
- 过滤参数都可省略，空串 = 不限制；`shop_id` 只有运营身份审计支持
- `actor_id` / `shop_id` / `target_id` 非法 UUID → `1003`
- `from` / `to` 用 RFC3339；格式错误或 `from > to` → `1003`
- `detail` 返回 JSON 对象，不是字符串
- `action` 精确匹配
- 按 `created_at DESC, id DESC` 排序，分页进 `meta`
- 身份审计已覆盖：角色组、运营账号、商户账号冻结 / 解冻、入驻申请通过 / 拒绝、
  重发邀请、店铺冻结 / 解冻
- 内容审计已覆盖：类目（创建 / 编辑 / 移动 / 启停 / 删除）、
  品牌（创建 / 编辑 / 启停 / 删除）、规格组 / 规格值（创建 / 编辑 / 删除）、
  参数 / 参数选项（创建 / 编辑 / 删除）、
  商户商品（创建 / 编辑 / 图集 / 参数 / 改价 / 上架 / 下架 / 归档 / 恢复）、
  SKU（新增 / 修改 / 删除 / 改价）
- 商户商品审计的 `actor_id` 是商户账号，`detail.shop_id` 是店铺；运营端内容审计可查
- 商品监管历史仍在 `catalog_db.product_moderation_logs`，暂未并入内容审计

### 运营端账号（列表 + 直接创建，2026-12-06 补）

权限：operator + `operator.account.manage`（目前只有 super_admin 的 `*`）。

| 接口 | 认证 | 成功 | 失败 |
|---|---|---|---|
| `GET /operator/operators?page=&page_size=` | operator + `operator.account.manage` | `data:[{id,username,email,role_id,role_code,role_name,status,must_change_password,avatar_url,created_at,updated_at}]` + `meta` | `1002` / `1005` |
| `POST /operator/operators` | operator + `operator.account.manage` | `{username,email,password,role_id}` → 运营账号 | `1003` 参数 / `1004` 用户名或邮箱占用 / `1005` |
| `PATCH /operator/operators/{id}` | operator + `operator.account.manage` | `{role_id}` → 运营账号 | `1003` 组不可用 / `1006` 超管 |
| `POST /operator/operators/{id}/disable` | operator + `operator.account.manage` | 账号（`disabled`） | `1006` 超管 |
| `POST /operator/operators/{id}/enable` | operator + `operator.account.manage` | 账号（`active`） | `1006` 超管 |
| `POST /operator/operators/{id}/reset-password` | operator + `operator.account.manage` | `{password}` → `200 + code:0` | `1003` 密码不合规 / `1006` 超管 |

- 直接建号，不走邮件；`must_change_password = true`
- 只能绑定非受保护角色组：`super_admin` 不能通过建号或换组分配
- 列表含 `super_admin` / `reviewer` / 自建角色组
- `super_admin` 账号不能被停用 / 重置 / 换组（`1006`）
- 停用 / 重置密码踢旧 session；重置后下次登录必须先改密
- 建号 / 换组 / 停用 / 启用 / 重置密码 + 审计同一事务

### 运营端角色组（2026-12-06 补）

权限：operator + `operator.role.manage`（目前只有 super_admin 的 `*`；reviewer 会 `1005`）。

| 接口 | 认证 | 成功 | 失败 |
|---|---|---|---|
| `GET /operator/permissions` | operator + `operator.role.manage` | `data:[{code,label,group_name,sort_order,assignable}]` | `1002` / `1005` |
| `GET /operator/roles` | operator + `operator.role.manage` | `data:[{id,code,name,is_protected,permissions,created_at,updated_at}]` | `1002` / `1005` |
| `POST /operator/roles` | operator + `operator.role.manage` | `{name, permissions[]}` → 角色组 | `1003` 名称 / 权限不合法 / `1004` 重名 / `1005` |
| `PATCH /operator/roles/{id}` | operator + `operator.role.manage` | `{name?, permissions?}` → 角色组 | `1003` / `1004` / `1006` 受保护或不存在 |
| `DELETE /operator/roles/{id}` | operator + `operator.role.manage` | `200 + code:0` | `1006` 受保护 / 还有账号 / 不存在 |

- 权限目录从 `identity_db.permissions` 读（`scope = operator`，43 条）
- 受保护角色返回 `permissions: ["*"]`；`reviewer` 返回真实权限码
- 角色列表一次批量查权限，避免 N+1
- 自建组保存权限时校验：码存在、scope 对齐、`assignable = true`
- 受保护组不能改 / 删；组里还有运营账号不能删
- 建组 / 改组 / 删组与 `audit_logs` 在**同一个事务**写入
  （`operator.role.created` / `.updated` / `.deleted`，带操作者、IP、UA、新旧权限）

### 商户端员工账号（2026-12-06 补）

权限：

- `GET /merchant/staff` → `staff.view`
- `POST /merchant/staff` → `staff.account.manage`

| 接口 | 认证 | 成功 | 失败 |
|---|---|---|---|
| `GET /merchant/staff?status=&keyword=&page=&page_size=` | merchant + `staff.view` | `data:[{id,username,email,role_id,role_code,role_name,status,must_change_password,avatar_url,created_at,updated_at}]` + `meta`；`status` = pending / active / disabled，`keyword` 匹配用户名 / 邮箱 / 昵称 | `1002` / `1003` / `1005` |
| `POST /merchant/staff` | merchant + `staff.account.manage` | `{username,email,password,role_id}` → 员工 | `1003` 参数 / `1004` 用户名或邮箱占用 / `1005` |
| `PATCH /merchant/staff/{id}` | merchant + `staff.account.manage` | `{role_id}` → 员工 | `1003` 组不可用 / `1006` 店主或别的店 |
| `POST /merchant/staff/{id}/disable` | merchant + `staff.account.manage` | 员工（`disabled`） | `1006` 店主或别的店 |
| `POST /merchant/staff/{id}/enable` | merchant + `staff.account.manage` | 员工（`active`） | `1006` 店主或别的店 |
| `POST /merchant/staff/{id}/reset-password` | merchant + `staff.account.manage` | `{password}` → `200 + code:0` | `1003` 密码不合规 / `1006` 店主或别的店 |

- 直接建号，不走邮件；`password_hash` 直接落库
- 只能绑定本店自建组；内置 `owner` 和别家店的组都返回 `1003`
- `must_change_password = true`；未改密前业务接口返回 `1008`，改密后自动清零
- `status`：`pending`（还没设密码）/ `active` / `disabled`
- 店主不能被这组接口操作（`1006`）；别的店员工统一 `1006`
- 换组立即生效（权限每次请求都重新查）；停用 / 重置密码会踢旧 session
- 重置密码后 `must_change_password = true`，下次登录必须先改密
- 建号 / 换组 / 停用 / 启用 / 重置密码 + 审计同一事务

### 商家端角色组（2026-12-06 补）

权限：merchant + `staff.role.manage`（目前只有 owner 的 `*`；自建组勾不到这个码）。

| 接口 | 认证 | 成功 | 失败 |
|---|---|---|---|
| `GET /merchant/permissions` | merchant + `staff.role.manage` | `data:[{code,label,group_name,sort_order,assignable}]` | `1002` / `1005` |
| `GET /merchant/roles` | merchant + `staff.role.manage` | `data:[{id,code,name,is_protected,permissions,created_at,updated_at}]` | `1002` / `1005` |
| `POST /merchant/roles` | merchant + `staff.role.manage` | `{name, permissions[]}` → 角色组 | `1003` / `1004` 重名或内置名 / `1005` |
| `PATCH /merchant/roles/{id}` | merchant + `staff.role.manage` | `{name?, permissions?}` → 角色组 | `1003` / `1004` / `1006` 受保护或别的店 |
| `DELETE /merchant/roles/{id}` | merchant + `staff.role.manage` | `200 + code:0` | `1006` 受保护 / 还有员工 / 别的店 |

- 角色列表只含：内置 `owner` + 本店自建组，不返回别家店的组
- 权限目录从 `identity_db.permissions` 读（`scope = merchant`，22 条）
- 受保护 `owner` 返回 `permissions: ["*"]`；`店主` 这个名字不能给自建组用
- 自建组保存权限时校验：码存在、scope 对齐、`assignable = true`
- 受保护组不能改 / 删；组里还有员工不能删；别的店的组统一 `1006`
- 建组 / 改组 / 删组与 `audit_logs` 同一事务：
  `merchant.role.created` / `.updated` / `.deleted`，带 `shop_id`、操作者、IP、UA、新旧权限

### 商家端店铺资料（2026-12-06 补）

| 接口 | 认证 | body | 成功 | 失败 |
|---|---|---|---|---|
| `GET /merchant/shop` | merchant + `shop.profile.view` | 无 | `data:{id,name,description,logo_url,status,created_at,updated_at}` | `1002` / `1005` |
| `PATCH /merchant/shop` | merchant + `shop.profile.edit` | `{description?}` | 同上 | `1002` / `1003` 超过 500 字 / `1005` |
| `POST /merchant/shop/logo` | merchant + `shop.logo.manage` | 原始图片字节，≤5 MB | `data:{logo_url}` | `1002` / `1003` 格式或大小 / `413` 超大 |

- `shops` 加 `description text`、`logo_key varchar(255)`；店名暂不允许商家改
- `PATCH` 不传 `description` = 不修改；传空串 / 全空格 = 清空
- logo key：`shops/{shop_id}/{uuid}.png`（`MediaKind::ShopLogo`，512 PNG）
- 上传顺序同头像：新图 → 写 DB → 删旧图；写 DB 失败删新图，删旧图失败只记日志
- `shop.profile.view` / `shop.profile.edit` / `shop.logo.manage` 目前只有 owner 的 `*` 能过；staff 授权等员工体系落地后再种

### 商品域（2026-12-06 补）

**写**

| 接口 | 认证 | body | 成功 | 失败 |
|---|---|---|---|---|
| `POST /merchant/products/images` | merchant + `product.images.manage` | 原始图片字节，≤5 MB | `data:{image_key,image_url}` | `1002` 未登录/冻结 / `1003` 格式或大小 / `413` 超大 / `5000` |
| `POST /merchant/products` | merchant + `product.create` + `product.price.edit` | `{category_id, brand_id?, name, subtitle?, description?, images[], skus[], attributes[]}` | `data:{id,shop_id,category_id,brand_id,name,subtitle,description,status,created_at,updated_at}` | `1002` / `1003` 参数或校验 / `1005` / `5000` |
| `POST /merchant/products/{id}/publish` | merchant + `product.publish` | 无 | `data:{id,status:"on_sale"}` | `1002` / `1003` 上架校验 / `1006` 不存在或不是自己的 |
| `POST /merchant/products/{id}/off-shelf` | merchant + `product.off_shelf` | 无 | `data:{id,status:"off_shelf"}` | `1002` / `1006` 草稿或不存在 |
| `PATCH /merchant/products/{id}` | merchant + `product.edit` | `{name?,subtitle?,description?,brand_id?}` | 完整商品详情 | `1002` / `1003` / `1006` 不存在 / 已归档 |
| `PATCH /merchant/products/{id}/attributes` | merchant + `product.attributes.manage` | `{attributes[]}`（整体替换） | 完整商品详情 | `1002` / `1003` / `1006` |
| `PUT /merchant/products/{id}/images` | merchant + `product.images.manage` | `{images[]}`（整体替换） | 完整商品详情 | `1002` / `1003` / `1006` |
| `POST /merchant/products/{id}/skus` | merchant + `product.sku.manage` + `product.price.edit` | SKU 规格组合 + 价格 | 完整商品详情 | `1002` / `1003` 组合重复 / `1006` |
| `PATCH /merchant/skus/{id}` | merchant + `product.sku.manage` | `{sku_code?,status?}` | 完整商品详情 | `1002` / `1003` / `1006` |
| `PATCH /merchant/skus/{id}/price` | merchant + `product.price.edit` | `{price_cents?,original_price_cents?}`（0 = 清空划线价） | 完整商品详情 | `1002` / `1003` / `1006` |
| `DELETE /merchant/skus/{id}` | merchant + `product.sku.manage` | 无 | 完整商品详情 | `1002` / `1006` 最后一个 SKU |
| `POST /merchant/products/{id}/archive` | merchant + `product.archive` | 无 | 详情 + `archived:true` | `1002` / `1006` |
| `POST /merchant/products/{id}/restore` | merchant + `product.restore` | 无 | 详情 + `archived:false` | `1002` / `1006` |

**读**

| 接口 | 认证 | 成功 | 失败 |
|---|---|---|---|
| `GET /merchant/products?status=&archived=&keyword=&page=&page_size=` | merchant + `product.view` | `data:{items:[{id,name,subtitle,status,archived,cover_image_url,min_price_cents,max_price_cents,sku_count,created_at,updated_at}]}` + `meta`；`keyword` 匹配商品名 / 副标题 / SKU 编码 | `1002` / `1003` / `1005` |
| `GET /merchant/products/{id}` | merchant + `product.view` | 商品主体 + 类目 / 品牌名 + 图集 + SKU（含规格值）+ 参数 | `1002` / `1003` / `1006` |
| `GET /products?category_id=&page=&page_size=` | 公开 | 只含 `on_sale`；`items:[{id,name,subtitle,cover_image_url,min_price_cents,max_price_cents}]` + `meta` | `1003` 类目 / 分页 |
| `GET /products/{id}` | 公开 | 商品主体 + 类目 + 店铺名 + 图集 + 在售 SKU + 参数 | `1003` / `1006` |

**创建规则**

- `category_id` 必填，必须存在、active、是叶子类目
- `brand_id` 可空；填了必须存在且 active
- 图片至少 1 张，恰好 1 张封面，`sort_order` 不重复，key 必须以 `products/{shop_id}/` 开头
- SKU 至少 1 个；同一商品内 `spec_signature` 唯一；所有 SKU 使用的规格组必须一致；价格整数分，划线价不得低于现价
- 参数必须属于商品类目；`select` 用 `option_id`，`text` / `number` 用 `value_text`；类目必填参数不能缺
- 创建后固定 `draft`；图片 / SKU / 参数与商品在**一个事务**里写入
- `shop_id` / `merchant_id` 由 gateway 从 token + identity 得到，走 gRPC metadata

**上架规则**

- 商品必须属于当前店铺；不存在 / 别人的商品统一 `1006 商品不存在`
- 上架前重新校验：至少一张图、恰好一张封面、至少一个 SKU、类目 active、品牌 active、必填参数齐全
- 重复上架 / 重复下架幂等；`draft` 直接下架返回 `1006`

**编辑规则**

- 类目创建后不可改；品牌可换 / 清空
- 参数整体替换：先校验再删旧行，同一事务
- 图片整体替换：新图写库提交后才删旧对象；旧对象删除失败只记日志
- SKU 规格组合（`spec_signature`）创建后不可变；价格 / 编码 / 状态可改；
  `original_price_cents: 0` = 清空划线价；至少保留 1 个 SKU
- 归档商品禁止编辑 / 参数 / 图片 / SKU / 上下架，返回 `1006 商品已归档，请先恢复`

**归档规则**

- 归档同时置为 `off_shelf` 并写 `archived_at`；恢复只清 `archived_at`，不会自动上架
- 商家列表默认排除归档；`?archived=true` 只看归档；公开列表 / 详情过滤归档
- 归档 / 恢复幂等

**店铺可见性（异步）**

```
运营冻结 / 解冻店铺
  → identity 事务：UPDATE shops + INSERT outbox_events
  → 发布任务：XADD shop.events（未发布事件每 500ms 重试）
  → catalog 消费者组 catalog-shop：XREADGROUP
  → 条件 UPSERT shop_visibility（只接受更大的 event_seq）
  → XACK；失败留 pending，XPENDING + XCLAIM 重试
  → 投递次数超限进 shop.events.dead
```

- 公开列表 `LEFT JOIN shop_visibility`：`frozen` 隐藏；没有投影行按 `active`（fail-open）
- 公开详情由 gateway 调 identity `GetShop`；店铺冻结返回 `1006`
- 投影对账（identity 全量重建）尚未做，见 §15 第 10 项

### 商品监管（运营端，2026-12-06 补）

权限：`product.view` / `product.force_off_shelf` / `product.allow_publish`（运营 scope）。

| 接口 | 认证 | 成功 | 失败 |
|---|---|---|---|
| `GET /operator/products?status=&shop_id=&archived=&keyword=&page=&page_size=` | operator + `product.view` | 全平台商品 + 店铺名 / logo；`keyword` 匹配商品名 / 副标题 / SKU 编码 | `1003` / `1005` |
| `GET /operator/products/{id}` | operator + `product.view` | 商品详情 + 店铺资料 + 强制下架信息 | `1005` / `1006` |
| `POST /operator/products/{id}/force-off-shelf` | operator + `product.force_off_shelf` | `{reason}` → 商品详情 | `1003` 原因 2–200 字 / `1006` 不在售或已归档 |
| `POST /operator/products/{id}/allow-publish` | operator + `product.allow_publish` | 商品详情（仍未上架） | `1006` 没被强制下架 |
| `GET /operator/products/{id}/moderation-logs?page=&page_size=` | operator + `product.view` | `data:[{id,product_id,shop_id,operator_id,action,reason,created_at}]` + `meta` | `1005` / `1006` |

- 强制下架：`status = off_shelf`，写 `forced_off_shelf_at / by / reason`
- 商家上架时检查强制标记：命中返回 `1006 商品已被运营强制下架`
- 「解除」只清标记，不自动上架；商家自己重新上架
- 监管历史写 `catalog_db.product_moderation_logs`（product / shop / operator / action / reason）
- 当前只支持强制下架在售商品；草稿 / 已下架 / 归档统一 `1006`

### 字典管理（运营端，2026-12-06 补）

权限按动作拆开：`category.view/create/edit/delete/move/enable/disable`、
`brand.view/create/edit/delete/enable/disable/logo.manage`、
`spec.view/spec.group.create|edit|delete/spec.value.create|edit|delete`、
`attribute.view/create/edit/delete/attribute.option.create|edit|delete`。
目前只有 super_admin 的 `*` 能过；reviewer 还没授。

**类目**

```
GET    /operator/categories?status=
POST   /operator/categories
PATCH  /operator/categories/{id}
DELETE /operator/categories/{id}
POST   /operator/categories/{id}/move
POST   /operator/categories/{id}/enable
POST   /operator/categories/{id}/disable
```

- 最多 3 级；同父类目名大小写不敏感唯一
- 移动不能形成环，移动后整棵子树深度仍 ≤ 3
- 删除只允许空类目（无子类目、无商品）
- 可见性沿祖先链判断：父类目停用 → 整棵子树隐藏

**品牌**

```
GET    /operator/brands?status=&page=&page_size=
POST   /operator/brands
PATCH  /operator/brands/{id}
DELETE /operator/brands/{id}
POST   /operator/brands/{id}/enable
POST   /operator/brands/{id}/disable
POST   /operator/brands/logo
```

- 品牌名大小写不敏感唯一；logo key 必须以 `brands/` 开头
- 有商品的品牌禁止删除
- 停用只影响新建 / 上架时能否选它，不影响已有商品展示
- `PATCH` 不传 `logo_key` = 不改；传空串 = 清空

**规格组 / 规格值**

```
GET    /operator/spec-groups
POST   /operator/spec-groups
PATCH  /operator/spec-groups/{id}
DELETE /operator/spec-groups/{id}
POST   /operator/spec-groups/{id}/values
PATCH  /operator/spec-values/{id}
DELETE /operator/spec-values/{id}
```

- 组名大小写不敏感唯一；同组值唯一，不同组可同值
- 被 SKU 使用的值 / 组禁止删除（1006）

**类目参数 / 参数选项**

```
GET    /operator/categories/{id}/attributes
POST   /operator/categories/{id}/attributes
PATCH  /operator/attributes/{id}
DELETE /operator/attributes/{id}
POST   /operator/attributes/{id}/options
PATCH  /operator/attribute-options/{id}
DELETE /operator/attribute-options/{id}
```

- 同类目下参数名大小写不敏感唯一
- `input_type`：`text` / `number` / `select`；只有 `select` 允许加选项
- 参数被商品使用后不能改输入类型、不能删除
- 有选项的 `select` 改成 `text` / `number` 前必须先删选项

### 商家端字典读取（2026-12-06 补）

认证：merchant；读取权限按资源分别要求 `category.view` / `attribute.view` / `brand.view` / `spec.view`。

```
GET /merchant/categories                     active 类目树，节点带 is_leaf
GET /merchant/categories/{id}/attributes     类目参数 + 选项
GET /merchant/brands                         只返回 active，分页
GET /merchant/spec-groups                    规格组 + 值
```

- 类目树只含 effective active；停用父类目后整棵子树不出现
- 品牌只返回 active
- 规格组没有状态，全部返回
- 商家创建商品时使用的 category_id / brand_id / spec_value_ids / attribute_id / option_id 都从这组接口取

---

## 8. proto 契约

> proto 是服务之间的合同；tonic 按合同生成 Rust 代码。合同里字段号才是身份，字段名只是给人看的。

命名用 **`Request` / `Response` 成对**（不用 `Reply`：那是老教程的口语，Google API 设计规范是 `Response` 派）。

```proto
syntax = "proto3";
package identity.v1;

service IdentityService {
  rpc RegisterCustomer(RegisterCustomerRequest) returns (RegisterCustomerResponse);

  rpc LoginCustomer(LoginCustomerRequest)       returns (LoginCustomerResponse);
  rpc LoginMerchant(LoginMerchantRequest)       returns (LoginMerchantResponse);
  rpc LoginOperator(LoginOperatorRequest)       returns (LoginOperatorResponse);

  rpc ValidateSession(ValidateSessionRequest)   returns (ValidateSessionResponse);

  rpc GetCustomer(GetCustomerRequest)           returns (GetCustomerResponse);
  rpc GetMerchant(GetMerchantRequest)           returns (GetMerchantResponse);
  rpc GetOperator(GetOperatorRequest)           returns (GetOperatorResponse);

  rpc Logout(LogoutRequest)                     returns (LogoutResponse);
}

message BusinessStatus { int32 code = 1; string message = 2; }

message ValidateSessionResponse {
  BusinessStatus status  = 1;
  bool           valid   = 2;
  string         user_id = 3;
  Role           role    = 4;
}
```

**接口按角色拆开（2026-11-22）**：请求里**没有 `role` 字段** —— 打哪个 rpc 就是哪个角色，
运行时传不错。三端的登录规则会分叉（商户查店铺状态、运营以后可能要 2FA），共享一个
`Login(role)` 会变成 `if role == ...` 的堆叠。共享的只有原子操作（归一化 / 验密 / token / session）。

**响应约定（2026-11-22）**：每个 `Response` 的第一个字段都是 `BusinessStatus`。

- 业务失败（凭证错 / 参数不合法 / 重名…）→ `Ok(Response{ status.code != 0 })`，**不是 `Err(Status)`**
- `tonic::Status` 只表示传输层故障（unavailable / timeout / internal），到 gateway 再映射成 4xx/5xx（§6）

⚠️ 2026-11-22 做过一次 **pre-release 字段号重置**（当时无外部客户端）。一旦 proto 对外发布，
这种重置永久禁止 —— 之后只能 `reserved` + 追加。

`GetCustomer` / `GetMerchant` / `GetOperator` 是 §15 第 7 条补的：`/me` 要 `username` / `email`，
而 `ValidateSession` 只回答「你是谁」。拆开各自只干一件事。

三个 `Get*Request` 的 `user_id` 只能由 gateway 从 session 推导后填充（IDOR 防线，见 §9.1）。

**proto 铁律：字段号才是身份，字段名不是。**

- 线上字节里传的是 `1: true` / `2: "0199..."`，没有 `user_id` 这几个字母
- 改名 `user_id` → `uid`：安全
- 改号 `user_id = 2` → `= 4`：**老客户端解析错位且不报错**
- 废弃字段号用 `reserved 3;` 焊死

⚠️ 生成的 `ValidateSessionResponse` 会和 `axum::response::Response` 撞名 → `use ... as SessionResp`。

`build.rs` 用 `protoc-bin-vendored` 提供 protoc，**不要求本机装 protoc**；开 `tonic-reflection`，
否则 `grpcurl list` 看不到服务，§10 第 6 步的验收会卡住。

> 业务 RPC 现在要求 `x-service-token`。直连验收用
> `grpcurl -plaintext -H "x-service-token: $INTERNAL_SERVICE_TOKEN" ...`；
> reflection 本身不校验令牌。

---

## 9. gateway 中间件

```rust
use axum_extra::extract::cookie::CookieJar;

async fn auth_middleware(
    State(state): State<AppState>,
    jar: CookieJar,
    mut req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let token = jar
        .get("session")
        .map(|c| c.value().to_owned())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let reply = state
        .identity
        .clone()                        // tonic client 内部是 Channel，clone 很便宜
        .validate_session(ValidateSessionRequest { token })
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .into_inner();

    if !reply.valid {
        return Err(StatusCode::UNAUTHORIZED);
    }

    req.extensions_mut().insert(CurrentUser {
        id: reply.user_id,
        role: reply.role,
    });

    Ok(next.run(req).await)
}
```

- 下游（catalog / order）**不再验 token**，只信任 gateway 注入的 `x-user-id` / `x-user-role`（走 gRPC metadata）
- 每个受保护请求多一跳 gRPC —— 以后可以加 5 秒本地缓存，现在不做

⚠️ 上面为了讲清主干省略了信封：真实实现里「未登录 / token 失效」是**业务失败**
（HTTP 200 + `code 1002`）；identity 连不上才是传输失败（4xx/5xx + `code 5000`）。
两类都在中间件内部处理完，返回 `Response` 而不是裸 `StatusCode`。见
`gateway/src/middleware/auth.rs`。中间件里还要**补 `trace_id`** 到 extension 和响应头。

### 9.1 IDOR 防线（2026-11-17 补）

`identity.GetCustomer(user_id)` 这类「按 id 查」的 rpc，**identity 不校验 id 是不是本人的**
（它无条件信任调用方 —— 因为端口不对外，只有 gateway 能连，见 §2）。

所以越权的唯一入口是 gateway。纪律三条：

1. **id 只能来自 token 推导**：middleware 调 `ValidateSession` 拿到 `user_id`，塞进
   `CurrentUser`；handler 只读 `CurrentUser.id`，**从不读请求体/查询参数里的 id**。
2. **`/customer/auth/me` 的请求 DTO 里没有 id 字段** —— 客户端连一个能填的地方都没有。
3. **将来要看别人的资料**（商品页显示卖家），必须是**另一条带授权规则的接口**，
   不是把 `GetCustomer` 放宽。

反面写法（一旦出现就等于把 `GetCustomer` 变成越权接口）：

```rust
let id = params.user_id.unwrap_or(current_user.id);   // ❌ 绝不这么写
```

另：**别拿 UUID v7 当"猜不到"的防线**。v7 前 48 位是毫秒时间戳，泄露注册时间；
剩下约 74 位随机位虽然枚举不动，但「不可猜测」不是授权手段。

### 9.2 权限中间件（2026-11-28 补）

- 文件：`gateway/src/middleware/permission.rs`，**挂在 auth 的内层**
- 取权限：按 `CurrentUser.role` 调 identity 的 `GetOperator` / `GetMerchant` ——
  不新增 rpc，也**不把权限塞进 session**（§4.4：权限会变，session 活 24h）
- 判定：`"*"` 放行（identity 已给 owner / super_admin 展开），否则**精确匹配**权限码；
  不匹配 → `200 + 1005`
- **layer 顺序**：axum 是「后加的先跑」，所以必须
  `.route_layer(require_permission(...)).route_layer(auth_middleware(...))`
  —— auth 在外层先跑，permission 才拿得到 `CurrentUser`
- 拿不到 `CurrentUser` = 装配错误 → **500 + error 日志**，绝不静默放行
- 顾客端没有权限体系；顾客路由误挂权限中间件时按 `1005` 处理并打 warn

---

## 10. 竖切八步（第一刀：`customers`，已完成）

判据是**能命令行看见**：建表 → entity → store → service → proto + tonic → `grpcurl` → gateway → `curl`。
第一刀已全部跑通，细节看 §16 第 1 项。

**两条留下的纪律**

1. **第 6 步不能跳**：`grpcurl` 直连验完 gRPC，再写 gateway；否则两个变量一起变，排不出来。
2. **复制到 merchants / operators 不是拷文件**：复用同一份 store / service / argon2 / `ValidateSession`，
   角色差异只允许是一个参数或一张表名。三份逐字节拷贝 = 踩坑 80。

> 当时的完整命令已过时；现在验收一律用 `grpcurl`（reflection）+ `curl`（gateway）。

## 11. 表归属

规则：**哪张表只被一个服务写，就放哪个库；被两个服务写，就是难点。**

| 库 | 表 |
|---|---|
| `identity_db` | `customers`、`merchants`、`operators`、`shops`、`merchant_applications`、`permissions`、`operator_roles`、`operator_role_permissions`、`merchant_roles`、`merchant_role_permissions`、`audit_logs`、`login_audits`、`outbox_events` |
| `catalog_db` | `categories`、`brands`、`products`、`product_images`、`spec_groups`、`spec_values`、`product_skus`、`sku_spec_values`、`attribute_definitions`、`attribute_options`、`product_attribute_values`、`shop_visibility`、`media_uploads` |
| `order_db` | `orders`、`order_items`、**`product_inventory`** |

> `shop_visibility` 是 catalog 的**读模型 / 投影**：写它的是 catalog 的消费者，数据源头是 identity 的 `shops`。

### 11.1 库存为什么放 order 库

横梁句：**「一致性边界优先于领域边界」**。

按领域，库存属于商品；按事务，库存必须跟订单在一起。用户原话：

> 就算通信失败了，库存表也不会出现减了，但没有创建订单这种事儿

收益：`扣库存 + 建订单` 变成**一次本地事务**，分布式事务从「需要解决」变成**「根本不存在」**。

代价三条：

1. `inventory.sku_id → catalog.product_skus` **无外键**，靠应用保证 + 对账
2. 补货 / 上架也得走这个服务 → 它应该叫 **trade / order**，不是「订单服务」
3. catalog 展示库存只能**跨库读**

本质是把「写跨库」换成「读跨库」：**写必须强一致，读可以短暂陈旧，这笔非常划算。**

### 11.2 商品列表带库存（方案 3）

列表问 catalog、库存问 order，由 **gateway 聚合**。三条硬前提：

1. 聚合必须在 **gateway**，不能让前端直连两个服务
2. **必须批量接口** `GET /stock?skus=A,B,C`，order 侧不许循环单查
3. **必须三态降级**：有货 / 无货 / **未知**（不报错）

代价：两次请求不是原子快照，不一致**无法消除**，只能 UI 兜底（「刚被抢完」而不是「系统错误」）。

### 11.3 账号三张表 + 店铺

| 表 | 是什么 | 密码 | 库 |
|---|---|---|---|
| `customers` | 顾客 | 自己的 | `identity_db` |
| `merchants` | 商户账号（人） | **自己的**（不挂在 customers 上） | `identity_db` |
| `operators` | 运营账号（人） | 自己的 | `identity_db` |
| `shops` | 店铺（经营主体） | — | `identity_db` |

表名按「**人是谁**」命名，不按「从哪进来」（旧叫 `backoffice`）也不按「多大权限」（`admin`）。
`shops` 是唯一例外 —— 它不是人，是经营主体。

⚠️ 三张账号表在**同一个库**、**同一个服务**里写 —— 这是定稿的重要简化：
不再有 `merchant` 服务，账号相关的写全在 identity 本地事务里完成，**没有跨服务写**。
但 session 里的 `role` 必须区分三者（踩坑 94：token 不带端类型 = 跨端串用）。

**店铺 ≠ 账号（2026-11-22 定）**：一个店铺可以有多个商户账号（店主 + 店小二）。
`merchants.shop_id` 指向 `shops`，`merchants.role_id` 指向 `merchant_roles`。
商品和订单只认 `shop_id` —— **人只是操作者，店铺才是归属**（店小二离职不影响商品）。

> **已定（2026-11-21 / 11-22）**：见 §11.4 —— 申请、店铺、商户账号是三张表；
> 审批时建 `shops` + 店主账号（`password_hash = NULL`）并发邀请邮件，商户自己设密。
> 权限组见 §11.5。

### 11.4 商户入驻：申请、店铺、账号（2026-11-21 / 11-22 定）

**准入生命周期 ≠ 经营生命周期**，所以不让一张表共用一个状态列（踩坑 95 的延伸）：

| 表 | 状态 | 谁写 |
|---|---|---|
| `merchant_applications` | `pending` / `approved` / `rejected` | 申请人提交，运营审核 |
| `shops` | `active` / `frozen` | 审批通过时插入；冻结 = 整店停业 |
| `merchants` | `active` / `frozen` | 审批通过时插入店主；冻结 = 单个账号停用 |

**商户与顾客没有任何外键关系**（§11.3）—— 用户是用户，商户是商户，申请是申请。
申请表不存 `applicant_id`：没有邮件服务时，靠顾客身份证明「谁提交的」反而引入耦合；
将来要做「申请人查进度」再加可空列即可，向后兼容。

**申请表不存密码**。审批通过时（**一个事务**）：

```
事务：  ① INSERT shops
        ② INSERT merchants (shop_id, role_id = owner, password_hash = NULL)
提交后：生成 setup:{token} → merchant:{id}:{version}（EX 7 天）+ 发邮件
商户：  点链接设密码 → 写 password_hash → DEL token
```

- **密码只有一个来源：商户自己输入的那一次**。不经过申请表、不经过邮件、运营看不到
- 「未激活」不是第三个状态值，而是 `password_hash IS NULL`
- 未激活时登录返回与密码错**完全相同**的 `200 + 1001`（防用户名枚举，踩坑 51）
- 邀请过期由运营「重发邀请」（重新生成 token，不重建账号）
- **同一套 token 机制给「忘记密码」和「邀请店小二」复用**，只是 TTL 不同
- **重发邀请必须让旧链接失效**：`setup_version:{merchant_id}` 版本 +1，
  token 值带版本号；旧 token 即使没被消费也对不上版本（同 session 版本号）

申请表列：`id / shop_name / username / email / status / reviewer_id / reviewed_at / review_note /
created_at / updated_at`；`reviewed_*` 可空无默认（踩坑 97），一条 CHECK 保证
「非 pending 必须有审核痕迹」（踩坑 103），待审唯一索引：`username` / `email` / `shop_name`，
**都带 `WHERE status='pending'`**（被拒后可再申请）。

⚠️ **跨表唯一性只能审批时再查一次**：申请表的索引只看得到待审申请，
已有的 `merchants.username` / `shops.name` 在别的表里。审批插入撞唯一约束 → `code 1004` + 回滚，
申请保持 pending。低并发够用，但这是踩坑 52 的同类 TOCTOU，别当成数据库层面 100% 拦死。

邮件：`lettre`（SMTP，`SMTP_TLS=none|starttls`）；开发期 Mailpit
（`ghcr.io/axllent/mailpit`，1025 SMTP / 8025 Web UI；本机 Docker Hub 拉不动，用 GHCR）。
**发信必须在事务提交之后**，且发信失败只记日志、不影响审批结果（通知是副作用，不是主流程）。

### 11.5 权限组（运营 / 商户）

两边都用 RBAC：**权限 → 组 → 人**，不往账号表上加布尔列。

| 端 | 组表 | 组-权限 | 人挂组 |
|---|---|---|---|
| 运营 | `operator_roles` | `operator_role_permissions (role_id, permission)` | `operators.role_id` |
| 商户 | `merchant_roles` | `merchant_role_permissions (role_id, permission)` | `merchants.role_id` |

- **权限目录在 `identity_db.permissions`**：`scope / code / label / group_name / sort_order`；
  `common::permission` 只保留路由要用的常量。新增权限 = 改常量 + 改路由 + 加种子迁移，
  不是纯后台操作
- **角色-权限授予在 `*_role_permissions`**；检查时读授予，不读目录。目录只回答
  「有哪些权限、叫什么、属于哪组」
- **超管 / 店主特判**：`role.code == "super_admin"` / `"owner"` 直接放行 ——
  否则每加一个新权限都要记得给它们授一遍，忘一次就把自己锁在门外
- 当前商户：`owner` 内置（`shop_id IS NULL`、`is_protected = true`）；自建组
  `shop_id` 非空、`code = UUID`。旧的全局 `staff` 已删除（没有账号引用）
- 运营：`super_admin` 内置（`is_protected = true`）；自建组平台范围
- **一个账号一个组**：`merchants.role_id` / `operators.role_id` 直接指向组，不用数组
- 角色组能勾哪些权限从 `permissions` 表读，保存时校验 `scope` 对齐；
  `assignable = false` 的权限（账号 / 角色管理）不能授给自建组
- 权限**不进 session**：session 活 24h，权限会变。gateway 每次查（或 5 秒缓存）
- 校验在 **gateway**（§9 的边界）；前端菜单按权限列表过滤，但服务端必须再拦一次
- 无权限 → `200 + code 1005`（§6）

### 11.6 媒体存储（2026-12-02 定，2026-12-04 已实现）

> 把 Garage 想成仓库：图片放进去，数据库只记货架号（key），浏览器用公开地址取图。

- **Garage**（S3 兼容，`dxflrs/garage:v2.5.0`）作对象存储；一个 bucket `media`
  · 前缀：`avatars/{role}/{user_id}/{uuid}.png`、`products/{shop_id}/{uuid}.jpg`
  · 公开读走 Garage website 模式：`http://media.localhost:3902/...`
- **共享库 `crates/media`**（不是独立服务）：
  · `upload_image(kind, owner, bytes) -> key`：解码 → 缩放 → 重新编码（去 EXIF）
  · 拒绝 SVG / 非图片 / 超过 5MB；`delete(key)`；`public_url(key)`
  · identity 已依赖；catalog 已复用；**不放 `common`**，避免 gateway 也被迫编译 S3 / 图片依赖
- **DB 只存 key**：三张账号表加 `avatar_key`；出参时用 `MEDIA_PUBLIC_BASE_URL` 拼 `avatar_url`
- **identity 已接**：三端 `POST/DELETE /xxx/auth/avatar`、`/me` 返回 `avatar_url`（12-04 验证）
- 换头像顺序：上传新 key → 更新 DB → 删旧对象；DB 更新失败则删新对象
- **catalog 已接**：`POST /merchant/products/images` 上传；创建商品带 `images` 列表
  （`image_key` + `sort_order` + `is_cover`），图片 URL 由 catalog 用 `public_url` 拼出
- **商品图配额 / GC（12-08）**：`catalog_db.media_uploads` 记账；每店 24 小时内最多 200 MB 上传；
  上传成功写一行，商品创建 / 换图在**同一事务**里把 key 标记为 consumed；
  catalog 后台每小时删除超过 24 小时仍未消费的对象和过期记账行，已消费对象只删记账行
- **永久配额（12-08）**：`product_images.size_bytes` 记录落库图片大小；
  店铺配额 = 已落库商品图总量 + 未消费上传量，总上限 5 GB/店；
  历史图片迁移时默认 0，新上传才精确计量

---

## 12. 技术选型

| 项 | 版本 / 决定 |
|---|---|
| axum | 0.8.9 |
| tonic | 0.14.9 + prost 0.14.5 + `tonic-prost` 0.14.9（codec，生成代码里会用到；见踩坑 129） |
| tonic-prost-build | 0.14.9（生成 server/client 代码）+ `protoc-bin-vendored` 3.3.0（自带 protoc，免装）。**tonic-build 0.14 只留 Service codegen，prost 部分已拆出**，见踩坑 129 |
| tonic-reflection | 0.14.9（配 `grpcurl`） |
| sea-orm | 2.0.4（`--no-default-features`，见踩坑 23） |
| PG | 17 |
| Valkey | 8（**redis-rs 1.8**，见踩坑 128；踩坑 69–73 是 fred 时代的历史记录） |
| 事件流 | Valkey Streams：`XADD` / `XREADGROUP` / `XACK` / `XPENDING` / `XCLAIM`；redis-rs 开 `streams` feature |
| JSON | `serde_json` + sea-orm `with-json`（outbox 的 `payload`） |
| tokio | 1.54.1 |
| 错误 | `thiserror` 2.0.21 |
| 重试 | `backon` 1.6.0 |
| 日志 | `tracing` 0.1.44 + `tracing-subscriber` 0.3.23 |
| 配置 | `dotenvy` 0.15.7 |
| 密码 | `argon2`（唯一实现在 `common`） |
| ID | `uuid`（**v7**） |
| Cookie | `axum-extra`（feature `cookie`） |
| 邮件 | `lettre` 0.11.24（`tokio1-rustls-tls`）；开发期 Mailpit（`ghcr.io/axllent/mailpit`，1025 SMTP / 8025 Web UI） |
| 对象存储 | Garage v2.5.0（S3 兼容；`dxflrs/garage`） |
| 图片处理 | `image` 0.25（解码 / 缩放 / 重编码，去 EXIF） |
| S3 客户端 | `rust-s3` 0.39（只给 `crates/media`） |

**明确不装**：Kafka、etcd / Consul、K8s、Jaeger、Envoy / Nginx、Redis Cluster。

> 邮件：`SMTP_TLS=none` 只给开发期 Mailpit；生产改 `starttls`，代码同一套。
> 正文必须显式 `ContentType::TEXT_PLAIN`，否则中文乱码（踩坑 130）。

**硬规则：每个组件必须能答「为什么选它 / 不加它会出什么事」。**
答不出来就不是选型，是收藏。

### 12.1 观测：不上 Jaeger 之后靠什么

> `trace_id` 是一次请求的追踪编号；四个进程的日志都带同一个号，出问题就按它 grep。

- `tracing` 结构化日志，字段固定 `trace_id` / `service` / `grpc.method` / `latency_ms`
- `trace_id` 从 gateway 生成（或从入站 header 取），**写进每个响应的信封**（§5）
- 跨服务传递：gateway → gRPC metadata `x-trace-id` → 下游 `tracing::Span` 里同名字段
- 排查手法：`grep <trace_id>` 一次串起四个进程的日志

代价：没有瀑布图，看不出「哪一跳慢了多少」—— 只能靠每跳自己打的 `latency_ms` 相加推断。
真需要瀑布图时再上 OTel，**但那时 `trace_id` 传导已经写好了**，改的只是 exporter。

### 12.2 开发期不写 Dockerfile

基础设施走 compose，四个服务在宿主机 `cargo run`：

- 改一行要重编：容器里 `docker build` 是分钟级，宿主机增量编译是秒级
- 四个进程四个终端能同时看日志（学分布式最需要这个），容器日志混在一起难跟
- 真要做时：**一个根 `Dockerfile` + `--bin` 选二进制**，多阶段构建。
  **别**写四份 `crates/<svc>/Dockerfile` —— 那是踩坑 80 的跨端拷贝

### 12.3 `.env` 键名

```
POSTGRES_URL_MAINTENANCE=postgres://runeshop:runeshop@localhost:5432/runeshop_ops
POSTGRES_URL_IDENTITY=postgres://runeshop:runeshop@localhost:5432/identity_db
POSTGRES_URL_CATALOG=postgres://runeshop:runeshop@localhost:5432/catalog_db
POSTGRES_URL_ORDER=postgres://runeshop:runeshop@localhost:5432/order_db
VALKEY_URL=redis://localhost:6379
SESSION_TTL_SECONDS=86400
IDENTITY_GRPC_ADDR=127.0.0.1:50051
IDENTITY_GRPC_URL=http://127.0.0.1:50051
CATALOG_GRPC_ADDR=127.0.0.1:50052
CATALOG_GRPC_URL=http://127.0.0.1:50052
INTERNAL_SERVICE_TOKEN=<gateway / identity / catalog 必须一致的长随机串>
SMTP_HOST=127.0.0.1
SMTP_PORT=1025
SMTP_TLS=none
MAIL_FROM=no-reply@runeshop.local
MERCHANT_APP_URL=http://localhost:5174
GARAGE_S3_ENDPOINT=http://127.0.0.1:3900
GARAGE_S3_REGION=garage
GARAGE_S3_BUCKET=media
GARAGE_S3_ACCESS_KEY=<garage key create 生成>
GARAGE_S3_SECRET_KEY=<garage key create 生成>
MEDIA_PUBLIC_BASE_URL=http://media.localhost:3902
MEDIA_MAX_UPLOAD_BYTES=5242880
# 可选：消费者 pending 接管阈值
SHOP_EVENT_MIN_IDLE_MS=60000
SHOP_EVENT_MAX_DELIVERIES=5
```

- **代码里 `env::var("X")` 的 X 必须和这里一字不差**（踩坑 7）
- **`.env` 是必须存在的文件**，缺了 `cargo run` 会直接退出，并提示「启动失败：缺少环境变量 X」
  —— 不是警告；容器里则靠 compose 的 `environment:` 注入，`dotenvy::dotenv().ok()` 静默跳过
- `POSTGRES_URL_MAINTENANCE` 指向 **`runeshop_ops`**，只给 `ensure_database` 用；业务服务不读它
- `sea-orm-cli` 只认 `DATABASE_URL` → 所有 CLI 命令**必须显式传 `-u`**（踩坑 16）
- 引导超管读 `BOOTSTRAP_ADMIN_USERNAME/EMAIL/PASSWORD`；`operators` 非空则跳过
- `SMTP_TLS=none` 只给开发期 Mailpit；生产改 `starttls`，代码不变
- `MERCHANT_APP_URL` 只用来拼邮件里的设密链接（商户端端口 `5174`）
- `GARAGE_S3_ACCESS_KEY/SECRET_KEY` 由 `garage key create` 生成，只进 `.env`；`MEDIA_*` 是媒体库配置
- `SHOP_EVENT_MIN_IDLE_MS` / `SHOP_EVENT_MAX_DELIVERIES` 可省略，代码默认 60000 / 5；开发期测试可调小
- Garage 初始化：`layout assign` → `key create` → `bucket create media` → `bucket website --allow media`（§1.1）

---

## 13. 目录结构

```
runeshop/
├── Cargo.toml                 # [workspace] members = ["crates/*", "migration-*"]
├── docker-compose.yml         # 只装基础设施（postgres + valkey），不挂 initdb
├── proto/                     # 唯一的契约来源
│   ├── identity.proto
│   ├── catalog.proto
│   └── order.proto
├── crates/
│   ├── common/                # lib：ApiCode、Role、信封、trace_id、password、config
│   ├── media/                 # lib：S3 + 图片处理（identity / catalog 共用）
│   ├── gateway/               # :8080  唯一说 HTTP 的进程（BFF + 协议翻译）
│   ├── identity/              # :50051 (:8081 only /healthz)
│   ├── catalog/               # :50052 (:8082 only /healthz)
│   └── order/                 # :50053 (:8083 only /healthz)
├── migration-identity/
├── migration-catalog/
└── migration-order/
```

三套 migration crate 的原因：**`seaql_migrations` 每个库各一张，互不相通**。

### 13.1 每个服务内部

```
crates/<service>/
├── src/
│   ├── main.rs             # 起 gRPC server + /healthz + 后台任务
│   ├── state/              # 进程级共享依赖（DB / client / config）
│   ├── model/              # sea-orm entity（只含自己库的表）
│   ├── store/              # SQL
│   ├── service/            # 业务规则
│   ├── grpc/               # proto 生成的 trait 实现
│   ├── outbox/             # identity：outbox 发布任务（后台）
│   └── shop_projection/    # catalog：店铺可见性消费者（后台）
└── build.rs                # tonic-prost-build（读 ../../proto）
```

`client.rs` 只有 gateway 需要（它调别人）。依赖方向单向向下，**不可倒置**：

```
grpc/（协议层） → service/（业务规则） → store/（SQL） → model/（entity）
```

catalog 的 `grpc/` 再按领域拆：`service.rs` 只做 CatalogService 的转发，
`product/`、`category.rs`、`brand.rs`、`spec.rs`、`attribute.rs` 各管一块。

catalog 的 `service/product.rs` 已拆成 `service/product/`：
`create / edit / sku / lifecycle / moderation / read / public` 按操作分文件，
`build / support / validate / types` 放共用类型和校验；`mod.rs` 只做模块声明和 re-export，
外部仍用 `service::product::xxx`。

identity 的 `service/application.rs` / `service/merchant.rs` 也已拆成子目录：
`application/{submit,list,review,invite}`、`merchant/{auth,profile,admin,support}`；
`mod.rs` 只做 re-export，外部仍用 `service::application::xxx` / `service::merchant::xxx`。

catalog 的 `grpc/product/` 同样按操作拆成 `write / lifecycle / moderation / read / upload / convert`，
加上原有的 `mapping / public`；gateway 的 `handler/merchant/product/` 拆成
`create / update / sku / lifecycle / read / upload / types / mapping`。
两处都由 `mod.rs` re-export，外部调用路径不变。

gateway 的 `router/operator.rs` 已拆成 `router/operator/`：
`auth / application / merchant / shop / catalog / account / product / audit` 各管一组路由，
`shared.rs` 放 `guarded` / `guarded_many`；`mod.rs` 只负责 merge。

crate 级：`common ← identity / catalog / order / gateway`；`gateway → 全部`；
**identity / catalog / order 之间零依赖**，需要协作一律走 gRPC。

---

## 14. 错误分层（对外收敛，对内细分）

```
StoreError     只表达「取数据失败 / 没找到」，不懂业务
    ↓ From
ServiceError   把技术错误翻译成业务语义
    ↓ From
ApiError       只负责传输层：gRPC Status → HTTP status，impl IntoResponse
```

- `StoreError` 只有 `NotFound` / `Technical` 两个变体（业务概念不归它）
- `From` **只包装不拆解**；变体 → status + code 的映射只写在 `IntoResponse` 里（踩坑 49）
- `Display` 用 `[变体名]` 前缀（日志可 grep），payload 写完整句子（踩坑 48）
- **对外只暴露 §6 那 5 个码**：同一个 `ServiceError::Conflict` 可能映射 1004，也可能映射 1003，
  由**调用现场**决定，不由变体决定

面试口径：**问「为什么要这一层」= 问「合了会出什么事」，答不出合并的代价就是没答。**

---

## 15. 待办 / 未决

| # | 事项 | 状态 | 倾向 |
|---|---|---|---|
| 1 | **商户入驻审核**（`merchant_applications` + 部分唯一索引 + CHECK） | **已定（11-21 / 11-22）** | 见 §11.4：申请 / 店铺 / 商户账号三张表；审批事务建 `shops` + 店主账号；申请表不存密码，邮件邀请设密；权限见 §11.5。**补正状态机仍未做**，等有需求再加 `need_more_info` |
| 2 | 对象存储 / 头像（Garage） | **已完成（12-04）** | 见 §11.6：三端上传 / 删除 + `/me` `avatar_url` 已验证；catalog 直接复用 `MediaStore`；不做 CDN / 签名 URL。**补充（12-08）**：商品图 24h 200MB/店 + 永久 5GB/店配额 + 未消费对象 GC |
| 3 | 异步（Redis Streams） | **基础链路完成（12-06）** | outbox + 发布任务 + 消费者组 + 投影 + `XPENDING` / `XCLAIM` 重试 + 死信已完成；不做 apalis。**未做**：投影对账、outbox 已发布行清理 |
| 4 | refresh token | 未讨论 | 现在只有 24h session，无刷新 |
| 5 | 全站限流 `429` | **基础完成（12-07）** | gateway 进程内固定窗口：全局 120/min、敏感 20/min、上传 10/min；多副本 / 分布式限流未做 |
| 6 | trace 可视化（OTel + Jaeger） | 本期不做 | §12.1 已把 `trace_id` 传导写好，将来只换 exporter |
| 7 | **第一刀的 proto 缺「查资料」的 rpc** | **已解决（11-22）** | 见 §8：拆成 `GetCustomer` / `GetMerchant` / `GetOperator` 三个独立 rpc，`ValidateSession` 保持「只回答你是谁」 |
| 8 | 邮箱修改 | v2 | 两步验证：新邮箱 token + 旧邮箱通知；不做资料页自由编辑 |
| 9 | 手机号 / 短信 | backlog | 没有短信通道；加了就要面对短信登录 / 2FA |
| 10 | 店铺冻结的公开可见性 | **已完成（12-06）** | outbox + Redis Streams + `catalog_db.shop_visibility` 投影；公开列表按投影过滤，详情由 identity `GetShop` 拦截。**未做**：identity 全量重建投影的对账任务 |

---

## 16. 进度（竖切路线）

**判据永远是「能在命令行看见」**，不是「代码写完了」。

- [x] **0. 骨架**（11-13）
      虚拟 workspace（`common` / `identity` / `gateway` / `migration-identity`）+ postgres/valkey + `ensure_database` 能建库
      验收：`Checking` 数 = `workspace_members` 数；`cargo run -p migration-identity` 后 `\l` 出现 `identity_db`
- [x] **1. 第一刀：`customers` 八步**（§10）✅ 2026-11-21
      进度：步 1 建表 ✅、步 2 entity ✅、步 3 store ✅、步 4 service ✅、
            **步 5 proto + tonic server ✅（50051 + reflection）**、
            **步 6 `grpcurl` 四连 ✅**、
            **步 7 gateway ✅：register / login / me / logout（auth 中间件 + Set-Cookie 四属性）**、
            **步 8 `curl` 四连 ✅**（无 Cookie / 伪造 token → 200 + 1002；登出后 `/me` 同样）
      验收：§10 第 6 步 `grpcurl` 四连 + 第 8 步 `curl` 四连全过
- [x] **2. 把第一刀的同一套实现用到 `merchants` / `operators`** ✅ 2026-11-26
      进度：三端 login / me / logout 全通（identity + gateway）；
            运营由 bootstrap 建第一个超管；Cookie 按端拆分（session_* 三个名字）
      验收：顾客 register / login；三端 login / me / logout 都通，`role` 各自正确（踩坑 94）
- [x] **3. 商户入驻审核 + 激活** ✅ 2026-11-29（设计见 §11.4）
      进度：identity 5 个 rpc（submit / list / approve 乐观抢单 / reject / set-password）；
            gateway 5 个路由 + 权限中间件（`merchant_application.list` / `.review`，无权限 1005）；
            审批通过 = 一个事务建 shops + merchants(owner, `password_hash = NULL`)，提交后
            发 setup token + 邀请邮件（lettre，链接 `{MERCHANT_APP_URL}/setup?token=...`）
            设密 = `GETDEL` 单次消费 + `password_hash IS NULL` 兜底
      **未做**：商户设密页面（前端）
      验收：提交 201 / 重复 1004 → 列表带 meta → approve 返 merchant_id → Mailpit 收到邮件
            → 邮件里拿 token（TTL 604800）→ 弱密码 1003（token 未烧）→ 设密成功
            → 商户登录成功 → token 再用 1006；已完成激活的账号 + 新 token → 1006
- [x] **3.5 运营端前端（NSH，`~/Projects/operator`）** ✅ 2026-12-02（`d842335`）
      登录 / `/me` / 登出、审核列表（分页 + status 筛选）、详情、通过 / 拒绝、明暗主题
      验收：`nsh check` / `nsh test --target web`；接口走 Caddy 同源代理（§17.1）
- [x] **3.6 账号资料：nickname** ✅ 2026-12-02
      三表加 `nickname`（可空）；`Update{Customer,Merchant,Operator}Profile` + `PATCH /xxx/auth/me`
      验收：三端改昵称 → `/me` 返回；短于 2 字符 1003；空串清空
- [x] **3.7 改密码 + 踢全端** ✅ 2026-12-02
      session 值带版本号（`session_version`）；`Change{Customer,Merchant,Operator}Password`
      成功清 Cookie；旧 session 版本对不上 → 1002
      旧密码错计入登录失败计数（5 次 → 1007）；密码长度 8–128 字符
      验收：顾客 / 商户改密 → 旧 Cookie 1002、旧密码 1001、新密码 0；版本 1；
            错 5 次旧密码 → 1007；超长密码 1003（登录侧 1001，不跑 Argon2）；
            并发两个改密 → 一个 0、一个 1006，只有赢家的新密码能登录
- [x] **3.8 重发邀请** ✅ 2026-12-02
      未激活商户列表 + `ResendMerchantInvite`；`setup_version + 1` 让旧链接失效
      验收：连发两次 → 旧 token 1006、新 token 0；激活后列表消失、再重发 1006
- [x] **3.9 登录成功审计** ✅ 2026-12-02
      `login_audits` 按月分区（主键 `(id, created_at)`）；session 写完后记录 role / user / IP / UA
      保留 6 个月：启动 + 每 24h 补建未来分区、DROP 过期分区
      验收：登录带 `User-Agent: audit-test/1.0` + `X-Forwarded-For: 10.7.7.7` → SQL 行正确；
            手工建 2025_01 分区后重启 → 被 DROP
- [x] **3.10 媒体基础设施 + 头像** ✅ 2026-12-04
      `[x]` Garage bucket `media`；`crates/media`（`rust-s3` + `image`）；上传 / 删除 / 公开 URL
      `[x]` 头像 PNG 512、商品图 JPEG 1600；非法 / 超大 / 非图片拒绝
      `[x]` 三表 `avatar_key`；`POST/DELETE /xxx/auth/avatar`（原始图片字节，≤5MB）
      `[x]` 三端 `/me` 返回 `avatar_url`
      验收：顾客上传 / 替换 / 删除；旧图 404；6MB → 413；非图片 → 1003；
            无 Cookie → 1002；商户上传 / 替换 / 删除；运营上传 / 删除
- [x] **4. 商品写** ✅ 2026-12-06
      完整商品域 12 张表：类目 / 品牌 / SPU / 图集 / 规格 / SKU / 参数
      完整创建：图片 + SKU + 参数一个事务；上架 / 下架幂等
      商品图上传：`POST /merchant/products/images`
      验收：创建成功；重复规格组合 / 缺图 / 缺必填参数等均 1003；上下架 1006 / 幂等
- [x] **5. 商品读** ✅ 2026-12-06
      商家端：列表（状态筛选 / 分页 / 封面 / 价格区间 / SKU 数）+ 详情（图集 / SKU 规格 / 参数）
      顾客端：只读 on_sale；分类筛选含子孙类目；详情经 gateway 调 identity 聚合店铺名
      店铺可见性：outbox + Redis Streams + `shop_visibility` 投影 + 公开列表过滤；
      消费者 pending 接管（`XPENDING` + `XCLAIM`）与死信已完成
      **未做**：投影对账、outbox 已发布行清理
- [x] **5.5 字典管理** ✅ 2026-12-06
      运营端：类目 / 品牌 / 规格组 / 规格值 / 类目参数 / 参数选项 CRUD
      商家端：类目树 / 参数 / 品牌 / 规格组只读
      权限：`category.manage` / `brand.manage` / `spec.manage` / `attribute.manage`
- [x] **5.6 商户端商品编辑 / 图片 / SKU / 归档** ✅ 2026-12-06
      编辑名称 / 副标题 / 描述 / 品牌；参数整体替换；图集整体替换（旧对象提交后清理）
      SKU 增删改：规格组合不可变、改编码 / 状态、单独改价、至少保留一个
      归档 `archived_at` 软删除 + 恢复；归档商品禁止编辑 / 上下架 / SKU 操作
      验收：编辑 / 参数 / 图集生效；SKU 组合重复 1003；最后一个 SKU 不能删；
            归档 / 恢复幂等；归档后公开列表归零
- [x] **5.7 店铺资料** ✅ 2026-12-06
      `shops` 加 `description` / `logo_key`；`GET/PATCH /merchant/shop` + `POST /merchant/shop/logo`
      `MediaKind::ShopLogo` → `shops/{shop_id}/{uuid}.png`；权限 `shop.profile`
      验收：简介修改 / 清空 / 超长 1003；logo 上传 / 替换后旧图 404；非图片 1003；无 Cookie 1002
- [x] **5.7.5 权限码细拆** ✅ 2026-12-06
      商户：商品 / 字典 / 店铺；运营：入驻 / 商户 / 店铺 / 字典
      同一路径不同方法分别挂权限；新增 SKU / 创建商品同时要求改价权限
      权限目录进 `identity_db.permissions`（18 商户 + 35 运营），common 只留路由常量
      验收：owner / super_admin 全通；reviewer 仍只有入驻审核权限
- [x] **5.8.0 角色组表结构** ✅ 2026-12-06
      `merchant_roles` 加 `shop_id` / `is_protected`；自建组按店唯一
      `operator_roles` 加 `is_protected`；`permissions` 加 `assignable`
      新增员工 / 账号 / 角色 / 审计权限码（商户 22、运营 43）
      验收：owner / super_admin 标记受保护；迁移后登录与列表正常
- [x] **5.8.1 运营端角色组只读接口** ✅ 2026-12-06
      `GET /operator/permissions`：从 DB 读运营权限目录
      `GET /operator/roles`：角色组 + 权限，受保护组返回 `["*"]`
      验收：super_admin 43 条权限 / 2 个角色；reviewer 访问 `1005`
- [x] **5.8.2 运营端角色组写接口 + 审计** ✅ 2026-12-06
      `POST/PATCH/DELETE /operator/roles`；权限校验 / 受保护角色 / 有账号不能删
      `audit_logs` 表：操作者、动作、目标、新旧权限、IP、UA
      验收：建组 / 改权限 / 删组成功；非可分配权限 1003；重名 1004；
            受保护组 1006；reviewer 1005；审计 3 条记录正确
- [x] **5.8.3 商户端角色组只读接口** ✅ 2026-12-06
      `GET /merchant/permissions`：从 DB 读商户权限目录（22 条）
      `GET /merchant/roles`：内置 owner + 本店自建组
      验收：owner 返回 `["*"]`；无 Cookie 1002
- [x] **5.8.4 商户端角色组写接口 + 审计** ✅ 2026-12-06
      `POST/PATCH/DELETE /merchant/roles`；shop_id 隔离 / 内置名保留 / 有员工不能删
      `audit_logs` 写 `scope = merchant` + `shop_id` + 新旧权限
      验收：建组 / 改名 / 删组成功；跨店 1006；owner 1006；非可分配 1003；重名 / 店主名 1004
- [x] **5.8.5 商户端员工列表 + 直接建号** ✅ 2026-12-06
      `GET /merchant/staff`（staff.view）+ `POST /merchant/staff`（staff.account.manage）
      直接设初始密码，写 `must_change_password = true`；只能绑本店自建组
      验收：建号 / 列表 / 登录 / 权限生效；跨店组 1003；重名 1004；员工访问角色管理 1005
- [x] **5.8.6 首次登录强制改密** ✅ 2026-12-06
      `/me` 返回 `must_change_password`；需要权限的接口在未改密前返回 `1008`
      改密成功清零标记 + 踢旧 session
      验收：staff1 未改密 1008；改密后 /me false、业务接口恢复；旧密码 1001、旧 Cookie 1002
- [x] **5.8.7 员工换组 / 停用 / 启用 / 重置密码** ✅ 2026-12-06
      `PATCH /merchant/staff/{id}`、`disable|enable`、`reset-password`
      店主不可操作；别的店 1006；停用 / 重置密码踢旧 session；全部写审计
      验收：换组权限立即变；停用后旧 Cookie 1002、登录 1002；重置后旧密码 1001、
            新临时密码登录 1008、改密后恢复
- [x] **5.8.8 运营账号列表 + 直接创建** ✅ 2026-12-06
      `GET /operator/operators` + `POST /operator/operators`
      只能绑非受保护角色组；写 `must_change_password = true`
      验收：建 auditor1 登录后 1008；super_admin 组 1003；重名 1004；弱密码 1003
- [x] **5.8.9 运营账号换组 / 停用 / 启用 / 重置密码** ✅ 2026-12-06
      `PATCH /operator/operators/{id}`、`disable|enable`、`reset-password`
      超管账号不可操作；停用 / 重置踢旧 session；全部写审计
      验收：换组 / 停用 / 重置 / 改密全通过；操作超管 1006；分配超管 1003
- [x] **5.9 审计查询** ✅ 2026-12-06
      `GET /operator/audit-logs`（scope=operator）
      `GET /merchant/audit-logs`（scope=merchant + 本店 shop_id）
      分页 + action 精确过滤；`detail` 返回 JSON 对象
      验收：运营 10 条 / 商户 10 条互不串；staff1 加 audit.view 后只看本店
- [x] **5.9.1 运营店铺资料补 logo / 简介** ✅ 2026-12-06
      `GET /operator/shops`、`GET /operator/shops/{id}` 返回 `logo_url` + `description`
      验收：邮件测试店 logo / 简介正常；未设置店铺返回空串
- [x] **5.9.2 运营商户详情** ✅ 2026-12-06
      `GET /operator/merchants/{id}`：账号 + 角色 + 状态 + 店铺 logo / 简介 + 注册时间
      验收：mailtest 详情正常；不存在 1006；未激活静态路由不受影响
- [x] **5.10 商品监管** ✅ 2026-12-06
      运营全平台商品列表 / 详情；强制下架 + 解除；商品详情带店铺 logo
      `products` 加强制下架字段；`product_moderation_logs` 记监管历史
      商家上架检查强制标记；解除后需商家自己上架
      验收：下架后商家上架 1006；解除后可上架；原因太短 1003；auditor 无权限 1005
- [x] **5.10.1 监管历史查询** ✅ 2026-12-06
      `GET /operator/products/{id}/moderation-logs`：分页 + 按商品过滤
      验收：主商品 2 条记录（强制下架 / 解除）；未知商品 1006；auditor 1005
- [x] **5.11 运营商户账号冻结 / 解冻** ✅ 2026-12-06
      `POST /operator/merchants/{id}/freeze|unfreeze`；冻结踢旧 session
      审计 `operator.merchant.frozen|unfrozen`，带 shop_id / IP / UA
      验收：冻结后旧 Cookie 1002、登录 1002；解冻恢复；auditor 1005
- [x] **5.11.1 运营写操作审计覆盖（第一批）** ✅ 2026-12-06
      `x-actor-id` metadata + `audit_context` 统一取 actor / IP / UA
      入驻申请通过 / 拒绝、重发邀请、店铺冻结 / 解冻全部写审计
      验收：5 类动作审计行带 shop_id / IP / UA；申请通过 / 拒绝各 1 条
- [x] **5.11.2 内容审计（字典全量）** ✅ 2026-12-06
      `catalog_db.catalog_audit_logs`；类目 / 品牌 / 规格组 / 规格值 / 参数 / 参数选项
      所有写操作与审计同一事务
      `GET /operator/catalog-audit-logs`（`audit.view`），支持 action 过滤 + 分页
      验收：23 条动作全部写入；detail 带旧值 / 新值；reviewer 1005、auditor 可见
- [x] **5.11.3 审计查询过滤** ✅ 2026-12-06
      两套审计支持 action / actor_id / target_type / target_id / from / to
      运营身份审计另支持 shop_id；商户审计固定本店
      验收：actor / target / shop / 时间过滤命中；非法 UUID / 时间 / 反向区间 → 1003
- [x] **5.11.4 列表关键词 / 筛选** ✅ 2026-12-07
      入驻申请：keyword（店铺名 / 用户名 / 邮箱）
      商户列表：keyword + role=owner|staff；店铺列表：keyword
      商户商品 / 运营商品：keyword（商品名 / 副标题 / SKU 编码）
      员工列表：status=pending|active|disabled + keyword
      验收：大小写不敏感命中、组合筛选、空结果、非法 role/status → 1003
- [x] **5.11.5 商品图配额 / 孤儿对象 GC** ✅ 2026-12-08
      `catalog_db.media_uploads`；每店 24h 最多 200 MB，上传成功记账
      商品创建 / 换图与消费标记同一事务；catalog 每小时清理 24h 未消费对象
      验收：上传记账、超额 1003、消费标记、GC 删除未消费对象 / 保留已消费对象
- [x] **5.11.6 商户商品操作审计** ✅ 2026-12-08
      SKU 改价、商品上架 / 下架 / 归档 / 恢复写 `catalog_audit_logs`
      审计与业务同一事务；actor 是商户账号，detail 带 shop_id
      验收：5 类动作各 1 条；运营端 `catalog-audit-logs` 可查
- [x] **5.11.7 商户商品全量审计** ✅ 2026-12-08
      商品创建 / 编辑 / 图集 / 参数 + SKU 新增 / 修改 / 删除
      审计与业务同一事务；gateway 统一补 actor / IP / UA
      验收：7 类动作各 1 条；旧值 / 新值进 detail
- [x] **5.11.8 失败登录审计** ✅ 2026-12-08
      `login_audits` 加 `outcome` / `failure_reason`，`user_id` 允许为空
      未知账号 / 错密码 / 未激活 / 冻结 / 停用 / 店铺冻结 / 超长密码
      验收：5 类失败原因写入；成功登录仍为 success；保留分区策略不变
- [x] **5.11.9 商品图永久存储配额** ✅ 2026-12-08
      `product_images.size_bytes` 记录落库图片大小；每店总上限 5 GB
      配额 = 已落库商品图 + 未消费上传；上传 / 创建 / 换图统一检查
      验收：新图 size_bytes 正确；伪造 5GB 已落库图片后上传返回 1003
- [ ] **6. 库存 + 读聚合**：`GET /stock?skus=...` 批量 + gateway 三态降级（§11.2）
- [ ] **7. 下单**：扣库存 + 建订单 = **一次本地事务**（§11.1 的兑现点）
- [ ] **8. 超时取消**：延迟队列 / 定时扫描
- [ ] **9. 支付回调**：幂等 + 重放 + 对账

---

## 17. 前端（独立仓库）

都是独立仓库，包管理一律 **bun**；`operator/` 和 `merchant/` 都已开工，`storefront/` 尚未开始。

| 目录 | 是什么 | 技术栈 | 状态 |
|---|---|---|---|
| `runeshop/` | **后端：gateway + 三个内部服务** | Rust + axum（gateway）/ tonic（gRPC）+ PG 17 + Valkey 8 | 开发中 |
| `operator/` | 运营后台 | **NSH 0.7.2（TSX）** + Tailwind；web target 静态 CSR | 认证、审核、商户、店铺、字典、类目参数、商品监管、角色组、运营账号、审计已完成 |
| `merchant/` | 商家中心 | **NSH 0.7.2（TSX）** + Tailwind；web target 静态 CSR | 认证、店铺资料、商品全链路、员工、角色组已完成；审计进行中 |
| `storefront/` | 用户端商店 | 原计划 Nuxt 4（SSR）+ Tailwind v4 + Pinia + Lucide | 未开工 |

| 项目 | 端口 | 调性 |
|---|---|---|
| `operator/` | 5173（Caddy 同源代理） | 企业风（深色侧栏 + 浅色内容） |
| `merchant/` | 5174 | 企业风 |
| `storefront/` | 5175 | **赛博朋克** |

NSH 自己的 dev server 在 `8790`；`5173` 是开发用的同源入口，见 §17.1。

### 17.1 operator / merchant（NSH）开发链路

NSH 的 web target 有一个硬限制：**fetch 只给页面同源发 Cookie**（等价 `credentials: same-origin`），
`credentials: "include"` 不能依赖。所以开发期不能靠 CORS，必须同源代理：

```
浏览器 ──> Caddy :5173 ──/api/*──> gateway :8080
                       └─ 其余 ──> nsh dev :8790
```

Caddyfile（`operator/dev/Caddyfile`）：

```caddyfile
http://localhost:5173 {
    handle_path /api/* {
        reverse_proxy 127.0.0.1:8080
    }
    handle {
        reverse_proxy 127.0.0.1:8790
    }
}
```

启动顺序：`nsh run --target web`（8790）→ `caddy run --config dev/Caddyfile` → 打开
`http://localhost:5173/`。**全程只用 `localhost`**，不要混 `127.0.0.1`（Cookie 按 host 存）。

生产同理由静态托管 / 反代承担：静态站和 `/api` 在同一个 origin，gateway 不需要 CORS。

命名口径：**对客产品按场景命名，内部工具按角色命名**。`storefront` 是「店」，`merchant` / `operator` 是「人」。
改 `operator/` 的理由是它和 `operators` 表、session 里的 `role: "operator"` 三处对齐；
`storefront` 不改是因为它是唯一 SSR 公网站点，叫 `customer` 会丢掉这层信息。

**共同约定（定稿后已改）**

| 项 | 做法 | 为什么 |
|---|---|---|
| 请求路径 | 前端打 `/api/...`，dev proxy 剥前缀转 `localhost:8080` | 上线换域名只改配置 |
| 开发代理（operator） | Caddy `:5173`：`/api/*` → `:8080`，其余 → NSH dev `:8790` | NSH web 的 Cookie 只发同源，不能靠 CORS |
| 登录态 | **httpOnly Cookie，前端不存 token** | XSS 偷不走；SSR 也能读（踩坑 104） |
| 响应信封 | `code !== 0` 就 throw，按 `code` 分支（§6） | `code` 不再等于 HTTP status |
| `meta` | 恒存在，可能是 `{}` | 分页读 `meta.total`，别判 `meta ?` |
| 登录态处理 | 按 `code` 走：1002 跳登录页（**在登录页不跳**） | 业务失败是 HTTP 200，不能靠 HTTP status 判断 |
| Cookie 名 | 按端区分：`session_customer` / `session_merchant` / `session_operator` | 浏览器不按端口隔离，同名会互相覆盖（踩坑 105） |
| SSR 取数据 | `$fetch(url, { headers: useRequestHeaders(['cookie']) })` | 服务端没有浏览器自动带 Cookie（踩坑 106） |

- `operator/` 已接后端：认证、入驻审核、商户、店铺、商品字典、类目参数、商品监管、角色组、运营账号、审计
- `merchant/` 已接后端：认证、店铺资料、商品全链路、员工、角色组；审计进行中
- `storefront/` 还没开工，别去旧仓库里「修」
- 两端都没有「路由守卫读 token」：登录态靠 `/auth/me` 探一次（operator 是 `/operator/auth/me`，merchant 是 `/merchant/auth/me`）

**storefront 视觉五条硬约束**

1. **不加圆角** —— 圆角是「柔和友好」的语言
2. **霓虹只占 10% 面积** —— 青/洋红只用在品牌、hover、主按钮、角标
3. **按钮靠亮度变化，不靠发光**
4. **网格只在登录/注册页**
5. **元信息用等宽字**（`font-mono` + `tracking-widest`）

品牌 mark 用 `Gem` 图标 —— 别自己画 SVG。

---

## 18. 踩坑记录（速查）

> 完整 1–140 条在 **`docs/pitfalls.md`**，编号是稳定标识，**不要重排**。
> 这里只留高频、和当前架构直接相关的。

| # | 一句话 | 场景 |
|---|---|---|
| 21 / 79 | 文件存在 ≠ 参与编译；空 `mod.rs` 会让子目录蒸发 | 新增模块 |
| 23 | sea-orm 默认不带驱动；显式 `sqlx-postgres` + runtime | 新建 crate |
| 26 | sea-query 列默认 NOT NULL，可空必须 `.null()` | 迁移 |
| 27 | 时间列用 `timestamptz` | 迁移 |
| 41 / 100 | 事务里只能传 `&txn`，传 `&db` 回滚失效 | 事务 |
| 49 | `From` 只包装，变体 → 状态只写在 `IntoResponse` | 错误 |
| 51 | 登录失败必须模糊，不能暴露账号是否存在 | 认证 |
| 52 | 先查后插有 TOCTOU；唯一约束兜底 | 注册 / 审批 |
| 54 | `?` 转换 + `Ok(...)` 补壳，缺一不可 | 错误 |
| 57 | axum `Json` 提取器自带 400 / 415 / 422 | handler |
| 58 | `route → layer → with_state`，顺序不能错 | router |
| 63 | 密码 / 昵称长度用 `chars().count()`，不是 `len()` | 校验 |
| 78 | 副作用必须在所有判定之后 | 登录 / 审批 |
| 82 | `cargo check` 绿 ≠ 逻辑对；warning 当 TODO | 收尾 |
| 94 | session token 必须带端类型，防跨端串用 | 认证 |
| 105 | Cookie 按域名共享，不看端口；三端必须不同名 | 认证 |
| 118 | workspace 三个静默错：glob、虚拟 manifest、feature | 新建 crate |
| 129 | tonic 0.14 拆成 tonic-prost-build / tonic-prost | proto |
| 130 | lettre 不带 `Content-Type`，中文正文会乱码 | 邮件 |
| 131 | `SADD` 的 1 = 新成员，不是新 key；TTL 用 `TTL == -1` | Valkey |
| 132 | 改密码也是旧密码猜解口，必须接失败计数 | 认证 |
| 133 | 密码要有上限，否则 Argon2 被超长输入拖垮 | 认证 |
| 134 | 改密码 UPDATE 带 `WHERE password_hash = 旧哈希` | 并发 |
| 135 | 重发邀请必须让旧 token 失效（`setup_version`） | 邀请 |
| 136 | 分区表主键必须含分区键；保留期用 DROP PARTITION | 审计 / 日志表 |
| 137 | outbox 事件必须和业务写在同一事务；发布任务单独重试 | 异步 |
| 138 | `XREADGROUP ... BLOCK` 会和客户端响应超时打架 | Redis Streams |
| 139 | `XAUTOCLAIM` 回复不带投递次数；用 `XPENDING` + `XCLAIM` | Redis Streams |
| 140 | `XACK` 只清 pending，不删消息 | Redis Streams |

## 19. 代码纪律（写代码前先看）

> 目标：半年后回来还能一眼看懂。**宁可多写一行直白代码，也不写一行需要猜的「聪明」代码。**

**命名**
- 名字回答「是什么 / 干什么」，不回答「怎么实现」；函数动词开头，布尔 `is_` / `has_` / `can_` 开头
- **能脱离目录独立读懂**：`apply` / `update` 看不出对象 → `apply_merchant` / `update_order_status`
- 集合复数（`users`）、单个单数（`user`）；宁可长，不要 `data` / `info` / `temp`；不造缩写（`db` / `id` / `url` 可以，`usr` / `val` 不行）

**卫兵写法**：参数不对 / 找不到 / 没权限 → 立刻 `return Err`，主干逻辑留在最外层缩进，嵌套最多两层。
用 `let Some(x) = ... else { return ... }`，别写「金字塔」。

**函数只做一件事**
- 判据：一句话说不清「它做什么」（需要「并且 / 然后」）→ 拆
- **超过 40 行先想拆，超过 60 行基本必须拆**
- 写库 / 写缓存 / 发消息**不要**和参数校验混在一起
- 层与层不越界：HTTP / Cookie 概念留 gateway，业务规则留 service，SQL 留 store，protobuf 只在 grpc/

**错误处理**
- **请求路径禁止 `unwrap()` / `expect()` / `panic!()`**（启动阶段可以用）
- 优先 `?`；补上下文用 `map_err`，别丢原始错误；不写 `let _ = result;` 吞错误
- 变体带 payload（`NotFound(String)`）；`From` 只包装不拆解
- 错误消息要能定位问题，但登录失败这类必须模糊（防枚举）
- **对内细分、对外收敛**：日志里想多细都行，响应里只给 §6 那 5 个码（§14）

**直白优先**
- 链式超过两步拆成有名字的中间变量；能用 `for` 就别硬凹 `fold`
- 魔法数字提常量；注释解释「为什么」，不解释「做了什么」

**收尾自查**
- `cargo check` 无新增 error / warning（warning 当 TODO，别用 `#[allow]` 藏）
- `grep -rn "unwrap()\|expect(" src/`，请求路径上的逐个确认
- 每个 `if` 代入「正常值 / 异常值」各验一遍（防布尔写反）
- 有副作用的代码（写库 / 写缓存 / 发消息 / Set-Cookie）是否在所有失败分支**之后**？（踩坑 78）
- 新增迁移是否注册到**对应的那个** `migration-*/src/lib.rs` 的 `migrations()`？（踩坑 21）
- 新增的 `mod` 是否都声明了？（踩坑 79 的空 `mod.rs` 会让整个子目录静默蒸发）
- proto 改字段是否只改名没改号？废弃字段号是否 `reserved`？

---

## 20. 约定

**通用**
- 镜像名 / 服务名 / 容器名一律小写
- 目录 / 模块 / 文件 / 函数一律 `snake_case`；类型 `UpperCamelCase`
- **目录名单数**：`user/` 不是 `users/`（`register/` 不是 `registers/`）
- **依赖一律用 `cargo add`**，不手写 Cargo.toml 版本
- 能用 sea-query DSL 表达的，**不手写原生 SQL**（原生 SQL 换库即废、拼错编译期不报错）
- 代码保持格式化后再保存（Zed 已开 `format_on_save`）

**边界（定稿后的四条硬线）**
- **一张表只被一个服务写**。被两个服务写 = 设计还没做完，回 §11 重新定归属
- **一个事务只在一个 database 内**。想跨库写 = 先问「这张表是不是放错库了」
- **只有 gateway 说 HTTP / JSON**。内部服务只挂 `/healthz`，业务全走 gRPC
- **禁止用 GET 做状态变更**（§4.3）

**迁移**
- 历史迁移**不能改**，只能追加 —— **例外**：本地开发库（无真实数据、无其他环境）可以重写，
  但必须同步重建开发库（踩坑 93）
- **DDL 一律原生 SQL**：迁移体用 `execute_unprepared("CREATE TABLE ...")`，不用 sea-query DSL。
  理由：enum / 部分索引 / CHECK / 触发器 / 分区都用 SQL 表达最直接，DSL 只是一层翻译。
  查询仍用 SeaORM；entity 由 `sea-orm-cli generate entity` 从库反读（**DB-first**），
  生成后人工删掉它给部分索引起的 `#[sea_orm(unique)]`
- **重建开发库的新办法**（11-13 起）：不必删卷。`DROP DATABASE identity_db` 后重跑
  `cargo run -p migration-identity` 即可 —— 建库和建表都在同一个二进制里（§1.2）
- `migration-identity` / `-catalog` / `-order` **各管各库**，条目录错 crate = 表建到别的库（`seaql_migrations` 不跨库）

**契约**
- **API 出参一律用 DTO，绝不把 entity 直接当 JSON 契约**（`password_hash` 会泄露；字段一改就破接口）
- proto 用 `Request` / `Response` 成对；**字段号才是身份**，改名安全、改号静默错位（§8）
- 生成类型与现有类型撞名，用 `as` 别名，**不要**为了避让去改 proto 名字
- 列表接口一律**后端分页**（`LIMIT/OFFSET` + 稳定排序 + tiebreaker，踩坑 101），
  分页信息进 `meta: {total, page, page_size}`，前端不做内存切片
- 写操作返回写后的那一行（`Model`），保持 `create_*` / `update_*` 一致

**数据表示**
- 金额一律 `Decimal` 或**整数分**，绝不用 `f64`（踩坑 37）
- 时间存 `timestamptz`，出参 **RFC3339 UTC**（踩坑 27）
- ID 一律 **UUID v7**
- 枚举 → API 字符串的映射放 `crates/common/src/status.rs`，不挂在某个服务里（跨服务共用）

**凭据 / 配置**
- 本地开发凭据（`runeshop`/`runeshop`）仅限本地，上线前必须换成环境变量注入
- `.env` 不入 git（`.gitignore` 已加 `*.env`）
- `SESSION_TTL_SECONDS` 与 Cookie 的 `Max-Age` **改一处必须改另一处**（§4.2）
