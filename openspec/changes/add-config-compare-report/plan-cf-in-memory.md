# План: единый источник данных для XML, `.cf` и конфигурации базы

Статус: **предложен, не реализован**.  
Область: `ibcmd-config-compare`, `ibcmd-apply-check`, `ibcmd-cf`,
`ibcmd-metadata-model`, CLI `config-compare`.

Файл назван по первому этапу (`.cf`), но описывает все три входа: XML-дерево,
`.cf` и активную конфигурацию базы данных.

## 1. Требования

1. Три входа: XML-дерево, `.cf`, конфигурация базы данных.
2. **Одна точка данных** для сравнения: `ConfigurationObjects`.
3. **Никаких временных файлов на диске.** CF и БД декодируются в память;
   XML-дерево только читается. `cf export`, `mssql-dump-config` и временные
   каталоги не используются.
4. На диск пишется только сам отчёт, и только если явно задан
   `--report-file`. Без него отчёт идёт в stdout.
5. Чтение источников — read-only.

## 2. Схема

```text
.xml ──► XML loader ──┐
.cf  ──► CF loader  ──┼──► ConfigurationObjects ──► diff_objects ──► build_report
БД   ──► DB loader  ──┘
```

`ConfigurationObjects` — единственный контракт между загрузкой и сравнением.
Ни `diff_objects`, ни `build_report` не принимают `Path`, `PackedCfArchive`,
`SqlExec` или признак «это CF/БД». Ветвление по типу входа допустимо только
внутри `load_source`.

## 3. Что уже есть

| Компонент | Что даёт | Как используется |
|---|---|---|
| `ibcmd_apply_check::plan::Plan` | строки дескрипторов + `root` → kinds, names, version, compat | общий план для CF и БД |
| `ibcmd_apply_check::plan::Decoder` | `kind` + строка → `Element` | общее декодирование CF и БД |
| `ibcmd_apply_check::sql::read_active` | активная `Config` базы → `Inputs` | вход БД |
| `ibcmd_apply_check::dbtree` | сравнение XML-дерева с БД | образец загрузки БД |
| `ibcmd_apply_check::trees::list/parse` | XML-дерево → объекты | вход XML |
| `ibcmd_apply_check::tree_diff::diff` | два `Element` → `Vec<Change>` | ядро сравнения |
| `ibcmd_cf::archive::PackedCfArchive` | `.cf` → storage entries | вход CF |
| `ibcmd_metadata_model::xml::MetadataXml` | XML → `Element` | вход XML и проверка |
| `ibcmd_config_compare` | `TreeDiff` → `Report` → txt/json | только рендер |

`ibcmd-dump`/`mssql_dump::model_export` для этого плана **не нужны**: у
`ibcmd-apply-check` уже есть `Plan`/`Decoder`, которые работают с теми же
строками без файлового экспорта.

## 4. Целевые интерфейсы

### 4.1. Единый контракт

```rust
pub struct TreeObject {
    /// `Catalogs/X.xml`, `Catalogs/X/Forms/F.xml`, `Configuration.xml`.
    pub rel: String,
    pub uuid: String,
    pub kind: String,
    pub element: Element,
}

impl TreeObject {
    /// Один конструктор для XML, CF и БД.
    pub fn from_element(rel: String, element: Element) -> Self;
}

/// Единственный вход сравнения. Ни путей источника, ни признака CF/БД.
#[derive(Default)]
pub struct ConfigurationObjects {
    pub objects: BTreeMap<String, TreeObject>,
    pub unreadable: Vec<(String, String)>,
}

pub fn diff_objects(
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
) -> TreeDiff;
```

`diff_objects` — переименованная/вынесенная общая часть `diff_trees`; сам
`diff_trees` остаётся тонкой обёрткой для `apply-check-trees`.

### 4.2. XML loader

```rust
pub fn read_tree_objects(root: &Path) -> Result<ConfigurationObjects>;
```

- обходит входной каталог;
- читает существующие `.xml`;
- `MetadataXml::parse` → `Element`;
- `TreeObject::from_element`;
- ничего не пишет.

### 4.3. CF loader (без `cf export`)

```rust
pub fn read_cf_objects(
    path: &Path,
    xml_version: Option<&str>,
) -> Result<ConfigurationObjects>;
```

Внутри:

1. `PackedCfArchive` из `ibcmd-cf`.
2. Разложить записи:
   - `root`, `version`, `versions` — служебные;
   - имя ровно `uuid` — дескриптор;
   - `uuid.N`, `configinfo`, `deleted` — тела/служебные, в модель
     дескрипторов не идут.
3. Инфлировать payload дескрипторов существующим декодером
   (`inflate_raw_deflate`/payload reader).
4. `Plan::build(descriptors, root, xml_version, &load_predefined)`.
5. `Decoder::for_comparison(plan.names, &plan.version, plan.compat, &[])`.
6. Для каждого `uuid` из `plan.kinds`:
   - `decoder.decode(kind, row)` → `Element`;
   - `rel` из `plan.names.name(uuid)` тем же правилом, что у XML-экспорта;
   - `TreeObject::from_element`.
7. Ошибки строк — в `ConfigurationObjects.unreadable`, отчёт всё равно
   строится.

Никакого временного XML-дерева, `write_document` и `cf export`.

### 4.4. DB loader (без dump)

```rust
pub fn read_database_objects(
    sql: &SqlExec,
    database: &str,
    xml_version: Option<&str>,
) -> Result<ConfigurationObjects>;
```

- `read_active(sql, database, xml_version)` — read-only чтение `Config`;
- `Plan::build(inputs.old_descriptors, inputs.old_root, ...)`;
- `Decoder` и `plan.kinds` — как у CF;
- `rel` из `plan.names`;
- ошибки строк — в `unreadable`.

Первый этап — **активная конфигурация** (`Config`). `ConfigSave` можно добавить
отдельным `DatabaseState::Staged`, не меняя контракт.

### 4.5. `Source` и одна точка загрузки

```rust
pub enum Source {
    Tree(PathBuf),
    Cf(PathBuf),
    Database { database: String },
}

pub fn source_from_path(path: &Path) -> Result<Source>;

/// Единственная точка, откуда сравнение берёт данные.
pub fn load_source(
    source: &Source,
    sql: Option<&SqlExec>,
    xml_version: Option<&str>,
) -> Result<ConfigurationObjects>;
```

`load_source` — единственная функция с `match Source`:

```rust
match source {
    Source::Tree(root) => read_tree_objects(root),
    Source::Cf(path) => read_cf_objects(path, xml_version),
    Source::Database { database } => {
        read_database_objects(sql.expect("DB source needs SQL"), database, xml_version)
    }
}
```

Инвариант: `diff_objects`, `compare` и `build_report` **не принимают**
`Source`, `Path`, `PackedCfArchive` или `SqlExec`. Если в них появилось
ветвление `if cf`/`if db`, это ошибка архитектуры.

## 5. CLI: синтаксис платформенного `/CompareCfg`

Имена и значения параметров — из документации платформы 8.5.4
(`Приложение 7`, `7.4.4.1. CompareCfg`):

```text
ibcmd-rs config-compare
  --FirstConfigurationType <TYPE>
  [--FirstName <NAME>]
  [--FirstFile <PATH>]
  [--FirstVersion <VERSION>]
  --SecondConfigurationType <TYPE>
  [--SecondName <NAME>]
  [--SecondFile <PATH>]
  [--SecondVersion <VERSION>]
  [--MappingRule ByObjectName|ByObjectIDs]
  [--Objects <FILE>]
  [--IncludeChangedObjects]
  [--IncludeDeletedObjects]
  [--IncludeAddedObjects]
  --ReportType Brief|Full
  --ReportFormat txt|mxl
  [--ReportFile <FILE>]
  --server <SERVER>
  [--database <DATABASE>]
  [--sql-user <USER>]
  [--sql-pwd <PASSWORD> | --sql-pwd-env <ENV>]
  [--xml-version <2.20|2.21>]
```

Соответствие источников:

| `*ConfigurationType` | Источник |
|---|---|
| `File` | `.cf` или XML-дерево (XML — расширение этого проекта) |
| `DBConfiguration` | активная `Config` базы, read-only |
| `MainConfiguration` | пока не реализовано; отказ с понятной ошибкой |
| `VendorConfiguration`, `ExtensionConfiguration`, `ExtensionDBConfiguration`, `ConfigurationRepository`, `ExtensionConfigurationRepository` | пока не реализовано; отказ |

`ReportFormat`:

- `txt` — платформенный формат, UTF-16LE + BOM + CRLF;
- `mxl` — распознаётся, но пока отказ «not implemented»;
- `json` — расширение этого проекта (UTF-8).

`ReportFile` в платформе обязателен; здесь допускается без него — тогда отчёт
идёт в stdout. Это единственное отклонение, и оно не создаёт файлов.

Примеры:

```text
config-compare --FirstConfigurationType File --FirstFile old.cf \
  --SecondConfigurationType File --SecondFile new.cf \
  --ReportType Full --ReportFormat txt --ReportFile report.txt

config-compare --FirstConfigurationType DBConfiguration \
  --SecondConfigurationType File --SecondFile new.xml \
  --database MyBase --server localhost \
  --ReportType Full --ReportFormat json
```

CLI не содержит собственной логики выбора источника:

```text
configure_source(first)  ──► load_source(first) ──┐
                                                   ├──► diff_objects ──► build_report
configure_source(second) ──► load_source(second) ──┘
```

`ReportFile` — единственная запись на диск, и только по явному запросу.
Без него `txt`/`json` идут в stdout.

## 6. Порядок работ

### Этап 1. Контракт и XML

- [ ] Ввести `TreeObject` и `ConfigurationObjects`.
- [ ] Вынести `diff_objects`; `diff_trees` — обёртка.
- [ ] `read_tree_objects` → `ConfigurationObjects`.
- [ ] CLI `config-compare` для пары XML-деревьев, вывод в stdout.

### Этап 2. CF без файлов

- [ ] `read_cf_objects` на `PackedCfArchive` + `Plan`/`Decoder`.
- [ ] Разбор имён записей (`root/version/versions`, `uuid`, `uuid.N`).
- [ ] `rel` из `plan.names`; ошибки — в `unreadable`.
- [ ] `config-compare old.cf new.cf` без временных файлов.
- [ ] Смешанная пара `.cf` + XML.

### Этап 3. База данных

- [ ] Публичный `read_database_objects` на `read_active` + `Plan`/`Decoder`.
- [ ] `Source::Database`, SQL-опции CLI.
- [ ] `config-compare db:MyBase new.xml`.
- [ ] `config-compare db:MyBase old.cf`.
- [ ] Проверить, что чтение `Config` только read-only.

### Этап 4. Паритет и приёмка

- [ ] `.cf` и его XML-выгрузка дают одинаковый отчёт.
- [ ] БД и её XML-выгрузка дают одинаковый отчёт.
- [ ] XML-пара не изменилась.
- [ ] `Catalog`-матрица: объекты 337/337, группы 851/851, имена листьев 0
      расхождений.
- [ ] `cargo fmt`, `clippy -D warnings`, тесты.

## 7. Критерии приёмки

1. `config-compare a.cf b.cf` не создаёт временных XML-файлов и не вызывает
   `cf export`.
2. `config-compare db:MyBase x.xml` не вызывает `mssql-dump-config` и не пишет
   временное дерево.
3. В коде загрузчиков нет `temp_dir`, `create_dir`, `fs::write` и аналогов;
   запись — только `--report-file`.
4. Отчёт для `.cf` совпадает с отчётом для XML-выгрузки того же `.cf`.
5. Отчёт для БД совпадает с отчётом для XML-выгрузки той же БД.
6. **Одна точка данных:** `diff_objects`, `compare` и `build_report` не
   содержат ветвления по типу входа и не принимают путей/архив/SQL; единственный
   `match Source` — в `load_source`.
7. XML-пара, CF-пара, DB-пара и смешанные пары проходят через один и тот же
   `ConfigurationObjects → diff_objects → build_report`.

## 8. Риски

| Риск | Решение |
|---|---|
| Не все виды имеют `decode_object` | `has_decoder`; ошибка строки в `unreadable`, отчёт не падает |
| `Plan` не назвал объект | `rel` по uuid, объект помечается как неразрешённый |
| Разные версии CF | `Plan`/`Decoder` уже версионные; проверить 8.3/8.5 на корпусах |
| Формы/модули не в отчёте | не декодировать; если нужны — отдельный проход по storage-записям |
| БД меняется во время чтения | читать в одной транзакции/снимке, только read-only |
| Большая конфигурация | по умолчанию модель в памяти; при необходимости — префильтр по хешам строк |
| Нет прав на `Config` | понятная ошибка подключения/прав, без fallback на временный dump |
