//! The platform's names of the report: the kind of an object, and the
//! property of an object or of an attribute (an ordinary attribute, a
//! standard attribute or a dimension — one class for the platform).

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

/// The metadata class of the node whose property the report names. The
/// platform keeps one vocabulary per class: an ordinary attribute, a standard
/// attribute and an external data source field spell the same XML tag
/// differently, and the platform's English report translates them separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeClass {
    Object,
    StandardAttribute,
    StandardTabularSection,
    Attribute,
    TabularSection,
    Dimension,
    Resource,
    Column,
    LineNumber,
    TurnoversOnly,
    Predefined,
    PredefinedItem,
    ExtDimensionType,
    CalculationType,
    AddressingAttribute,
    Field,
    Table,
    Cube,
    DimensionTable,
    Function,
    Form,
    Template,
    Command,
    EnumValue,
    Operation,
    Parameter,
    Method,
    UrlTemplate,
    IntegrationServiceChannel,
    Recalculation,
}

impl NodeClass {
    /// The class of the XML element a change path steps through.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let class = match tag {
            "StandardAttribute" | "StandardAttributes" => Self::StandardAttribute,
            "StandardTabularSection" | "StandardTabularSections" => Self::StandardTabularSection,
            "Attribute" => Self::Attribute,
            "TabularSection" => Self::TabularSection,
            "Dimension" => Self::Dimension,
            "Resource" => Self::Resource,
            "Column" => Self::Column,
            "LineNumber" => Self::LineNumber,
            "TurnoversOnly" => Self::TurnoversOnly,
            "Predefined" => Self::Predefined,
            "ExtDimensionType" => Self::ExtDimensionType,
            "CalculationType" => Self::CalculationType,
            "AddressingAttribute" => Self::AddressingAttribute,
            "Field" => Self::Field,
            "Table" => Self::Table,
            "Cube" => Self::Cube,
            "DimensionTable" => Self::DimensionTable,
            "Function" => Self::Function,
            "Form" => Self::Form,
            "Template" => Self::Template,
            "Command" => Self::Command,
            "EnumValue" => Self::EnumValue,
            "Operation" => Self::Operation,
            "Parameter" => Self::Parameter,
            "Method" => Self::Method,
            "URLTemplate" => Self::UrlTemplate,
            "IntegrationServiceChannel" => Self::IntegrationServiceChannel,
            "Recalculation" => Self::Recalculation,
            _ => return None,
        };
        Some(class)
    }

    /// The class whose vocabulary this one borrows: a predefined item borrows
    /// the predefined section's names.
    fn family(self) -> Self {
        match self {
            Self::PredefinedItem => Self::Predefined,
            other => other,
        }
    }

    /// The class keeps the concatenated identifiers the platform prints even
    /// in an English report (`СвязиПараметровВыбора`, `БыстрыйВыбор`).
    fn is_standard(self) -> bool {
        matches!(
            self.family(),
            Self::StandardAttribute
                | Self::StandardTabularSection
                | Self::LineNumber
                | Self::TurnoversOnly
                | Self::Predefined
                | Self::ExtDimensionType
                | Self::CalculationType
        )
    }

    /// The class key of the bundled vocabularies.
    fn key(self) -> &'static str {
        match self.family() {
            Self::Object => "Object",
            Self::StandardAttribute => "StandardAttribute",
            Self::StandardTabularSection => "StandardTabularSection",
            Self::Attribute => "Attribute",
            Self::TabularSection => "TabularSection",
            Self::Dimension => "Dimension",
            Self::Resource => "Resource",
            Self::Column => "Column",
            Self::LineNumber => "LineNumber",
            Self::TurnoversOnly => "TurnoversOnly",
            Self::Predefined => "Predefined",
            Self::PredefinedItem => "PredefinedItem",
            Self::ExtDimensionType => "ExtDimensionType",
            Self::CalculationType => "CalculationType",
            Self::AddressingAttribute => "AddressingAttribute",
            Self::Field => "Field",
            Self::Table => "Table",
            Self::Cube => "Cube",
            Self::DimensionTable => "DimensionTable",
            Self::Function => "Function",
            Self::Form => "Form",
            Self::Template => "Template",
            Self::Command => "Command",
            Self::EnumValue => "EnumValue",
            Self::Operation => "Operation",
            Self::Parameter => "Parameter",
            Self::Method => "Method",
            Self::UrlTemplate => "UrlTemplate",
            Self::IntegrationServiceChannel => "IntegrationServiceChannel",
            Self::Recalculation => "Recalculation",
        }
    }
}

/// The names the report prints for XML elements.
pub trait Labels {
    fn kind<'a>(&self, tag: &'a str) -> &'a str;
    fn property<'a>(&self, owner: &str, tag: &'a str) -> &'a str;
    /// The property of a node of a metadata class. The class decides the
    /// wording; `owner` stays the object kind for the labels that belong to
    /// the object itself.
    fn property_of<'a>(&self, class: NodeClass, owner: &str, tag: &'a str) -> &'a str {
        let _ = class;
        self.property(owner, tag)
    }

    fn standard_attribute<'a>(&self, object_kind: &str, tag: &'a str) -> &'a str {
        self.property(object_kind, tag)
    }

    /// The vocabulary language of the report.
    fn language(&self) -> crate::values::Language {
        crate::values::Language::Russian
    }

    /// The language of the metadata names (kinds, type groups, type names).
    /// The platform follows the configuration's own language there, not the
    /// report's.
    fn kind_language(&self) -> crate::values::Language {
        self.language()
    }
}

pub struct Russian;

/// The platform's English property names. The configuration's own kind names
/// stay in its language, as the platform keeps them.
pub struct English;

const PROPERTY_LABELS_EN: &str = include_str!("../data/property-labels-en.json");
const PROPERTY_NAMES_EN: &str = include_str!("../data/property-names-en.json");
const CLASS_LABELS_EN: &str = include_str!("../data/class-labels-en.json");

#[derive(Deserialize)]
struct Vocabulary {
    entries: HashMap<String, String>,
}

#[derive(Deserialize)]
struct ClassVocabulary {
    labels: HashMap<String, String>,
}

/// The English names of a class's properties, keyed by the class and the
/// platform's own name of the property. Measured on the all-kinds pair: the
/// standard classes keep the configuration language there, and are absent.
static CLASSES_EN: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str::<ClassVocabulary>(CLASS_LABELS_EN)
        .expect("the bundled class vocabulary is valid JSON")
        .labels
});

static PROPERTIES_EN: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str::<Vocabulary>(PROPERTY_LABELS_EN)
        .expect("the bundled English property vocabulary is valid JSON")
        .entries
});

static NAMES_EN: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str::<Vocabulary>(PROPERTY_NAMES_EN)
        .expect("the bundled English name vocabulary is valid JSON")
        .entries
});

impl Labels for English {
    fn kind<'a>(&self, tag: &'a str) -> &'a str {
        // The English report names a metadata kind by its internal name
        // (`CommonForm`), not by a translated phrase.
        tag
    }

    fn property<'a>(&self, owner: &str, tag: &'a str) -> &'a str {
        // A standard attribute's own properties keep the configuration
        // language; an ordinary attribute's properties are translated.
        if owner.starts_with("StandardAttribute") {
            return Russian.property("StandardAttribute", tag);
        }
        if matches!(
            owner,
            "Attribute"
                | "TabularAttribute"
                | "TabularSection"
                | "Field"
                | "Table"
                | "Cube"
                | "DimensionTable"
                | "Function"
                | "ExternalDataSource"
                | "AccountingFlag"
                | "ExtDimensionAccountingFlag"
        ) {
            if let Some(name) = STANDARD_ATTRIBUTE_PROPERTIES_EN
                .iter()
                .find_map(|(name, label)| (*name == tag).then_some(*label))
            {
                return name;
            }
        }
        if tag == "StandardAttributes" {
            return "Standard attributes";
        }
        if tag == "StandardTabularSections" {
            return "Standard tabular sections";
        }
        let key = format!("{owner}|{tag}");
        if let Some(name) = PROPERTIES_EN.get(&key) {
            return name.as_str();
        }
        if let Some(name) = NAMES_EN.get(tag) {
            return name.as_str();
        }
        Russian.property(owner, tag)
    }

    fn property_of<'a>(&self, class: NodeClass, owner: &str, tag: &'a str) -> &'a str {
        // A standard attribute's own properties keep the configuration
        // language (`СвязиПараметровВыбора`), whatever the report language.
        if class.is_standard() {
            return Russian.property_of(class, owner, tag);
        }
        let russian = Russian.property_of(class, owner, tag);
        // The class's measured vocabulary wins for a class node: a dimension's
        // `Режим пароля` is `Conceal value`, not the attribute table's
        // `Password Mode`.
        if class != NodeClass::Object
            && let Some(name) = CLASSES_EN.get(&format!("{}|{russian}", class.key()))
        {
            return name.as_str();
        }
        // A measured name of the object kind resolves the tags that share a
        // Russian name but differ in English (`Periodicity` on a calculation
        // register is `Period`).
        let key = format!("{owner}|{tag}");
        if let Some(name) = PROPERTIES_EN.get(&key) {
            return name.as_str();
        }
        // An object-level property that no kind table names (`Predefined` on
        // a web socket client) is still in the measured object vocabulary.
        if class == NodeClass::Object
            && let Some(name) = CLASSES_EN.get(&format!("Object|{russian}"))
        {
            return name.as_str();
        }
        self.property(owner, tag)
    }

    fn standard_attribute<'a>(&self, object_kind: &str, tag: &'a str) -> &'a str {
        Russian.property(object_kind, tag)
    }

    fn language(&self) -> crate::values::Language {
        crate::values::Language::English
    }
}

/// A report's two vocabularies: the kind names follow the configuration's
/// language, the property names the report's language.
pub struct ReportVocabulary<'a> {
    pub kinds: &'a dyn Labels,
    pub properties: &'a dyn Labels,
    /// The language of the metadata names inside a value (`Languages`, the
    /// `Style.Основной` of a content entry, `Число` of a type). 8.5 follows
    /// the report, 8.3.27 the configuration.
    pub content_language: crate::values::Language,
}

impl Labels for ReportVocabulary<'_> {
    fn kind<'a>(&self, tag: &'a str) -> &'a str {
        self.kinds.kind(tag)
    }

    fn property<'a>(&self, owner: &str, tag: &'a str) -> &'a str {
        self.properties.property(owner, tag)
    }

    fn property_of<'a>(&self, class: NodeClass, owner: &str, tag: &'a str) -> &'a str {
        self.properties.property_of(class, owner, tag)
    }

    fn standard_attribute<'a>(&self, object_kind: &str, tag: &'a str) -> &'a str {
        self.properties.standard_attribute(object_kind, tag)
    }

    fn language(&self) -> crate::values::Language {
        self.properties.language()
    }

    fn kind_language(&self) -> crate::values::Language {
        self.content_language
    }
}

/// The owner class, the XML property name and the printed name. Measured on
/// every proven kind (`openspec/changes/add-config-compare-report/evidence/`).
#[rustfmt::skip]
const PROPERTIES: &[(&str, &str, &str)] = &[
    // The configuration root: the platform's names of `Configuration/Properties`.
    ("Configuration", "ConfigurationExtensionPurpose", "Назначение расширения конфигурации"),
    ("Configuration", "KeepMappingToExtendedConfigurationObjectsByIDs", "Поддерживать соответствие объектам расширяемой конфигурации по внутренним идентификаторам"),
    ("Configuration", "NamePrefix", "Префикс имен"),
    ("Configuration", "ConfigurationExtensionCompatibilityMode", "Режим совместимости расширения конфигурации"),
    ("Configuration", "DefaultRunMode", "Основной режим запуска"),
    ("Configuration", "ScriptVariant", "Вариант встроенного языка"),
    ("Configuration", "IncludeHelpInContents", "Включать в содержание справки"),
    ("Configuration", "UseManagedFormInOrdinaryApplication", "Использовать управляемые формы в обычном приложении"),
    ("Configuration", "UseOrdinaryFormInManagedApplication", "Использовать обычные формы в управляемом приложении"),
    ("Configuration", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("Configuration", "BinaryDataStorageMode", "Режим хранилища двоичных данных"),
    ("Configuration", "BinaryDataBlockStorageUseMode", "Режим использования хранилища блокировки двоичных данных"),
    ("Configuration", "ObjectAutonumerationMode", "Режим автонумерации объектов"),
    ("Configuration", "ModalityUseMode", "Режим использования модальности"),
    ("Configuration", "SynchronousPlatformExtensionAndAddInCallUseMode", "Режим использования синхронных вызовов расширений платформы и внешних компонент"),
    ("Configuration", "SynchronousExtensionAndAddInCallUseMode", "Режим использования синхронных вызовов расширений и внешних компонент"),
    ("Configuration", "CompatibilityMode", "Режим совместимости"),
    ("Configuration", "InterfaceCompatibilityMode", "Режим совместимости интерфейса"),
    ("Configuration", "DatabaseTablespacesUseMode", "Режим использования табличных пространств"),
    ("Configuration", "Vendor", "Поставщик"),
    ("Configuration", "Version", "Версия"),
    ("Configuration", "UpdateCatalogAddress", "Адрес каталога обновлений"),
    ("Configuration", "BriefInformation", "Краткая информация"),
    ("Configuration", "DetailedInformation", "Подробная информация"),
    ("Configuration", "Copyright", "Авторские права"),
    ("Configuration", "VendorInformationAddress", "Адрес информации о поставщике"),
    ("Configuration", "ConfigurationInformationAddress", "Адрес информации о конфигурации"),
    ("Configuration", "Caption", "Заголовок"),
    ("Configuration", "ShortCaption", "Краткий заголовок"),
    ("Configuration", "DefaultLanguage", "Основной язык"),
    ("Configuration", "DefaultStyle", "Основной стиль"),
    ("Configuration", "MainClientApplicationWindowMode", "Режим основного окна клиентского приложения"),
    ("Configuration", "DefaultInterface", "Интерфейс по умолчанию"),
    ("Configuration", "UsePurposes", "Назначения использования"),
    ("Configuration", "AdditionalFullTextSearchDictionaries", "Дополнительные словари полнотекстового поиска"),
    ("Configuration", "Content", "Состав"),
    ("Configuration", "DefaultRoles", "Основные роли"),
    ("Configuration", "CommonSettingsStorage", "Хранилище общих настроек"),
    ("Configuration", "ReportsUserSettingsStorage", "Хранилище пользовательских настроек отчетов"),
    ("Configuration", "ReportsVariantsStorage", "Хранилище вариантов отчетов"),
    ("Configuration", "FormDataSettingsStorage", "Хранилище настроек данных форм"),
    ("Configuration", "DynamicListsUserSettingsStorage", "Хранилище пользовательских настроек динамических списков"),
    ("Configuration", "URLExternalDataStorage", "Хранилище внешних данных навигационных ссылок"),
    ("Configuration", "DefaultReportForm", "Основная форма отчета"),
    ("Configuration", "DefaultReportVariantForm", "Основная форма варианта отчета"),
    ("Configuration", "DefaultReportSettingsForm", "Основная форма настроек отчета"),
    ("Configuration", "DefaultDynamicListSettingsForm", "Основная форма настроек динамического списка"),
    ("Configuration", "DefaultSearchForm", "Основная форма поиска"),
    ("Configuration", "HomePageWorkArea", "Рабочая область начальной страницы"),
    ("Configuration", "ClientApplicationInterface", "Интерфейс клиентского приложения"),
    ("Configuration", "DefaultDataHistoryChangeHistoryForm", "Основная форма истории изменений истории данных"),
    ("Configuration", "DefaultDataHistoryVersionDataForm", "Основная форма данных версии истории данных"),
    ("Configuration", "DefaultDataHistoryVersionDifferencesForm", "Основная форма различий версий истории данных"),
    ("Configuration", "DefaultCollaborationSystemUsersChoiceForm", "Основная форма выбора пользователей системы взаимодействия"),
    ("Configuration", "DefaultConstantsForm", "Основная форма констант"),
    ("Configuration", "DefaultConstantForm", "Основная форма константы"),
    ("Configuration", "DefaultReportAppearanceTemplate", "Основной макет оформления отчета"),
    ("Configuration", "RequiredMobileApplicationPermissions", "Требуемые разрешения мобильного приложения"),
    ("Configuration", "UsedMobileApplicationFunctionalities", "Используемая функциональность мобильного приложения"),
    ("Configuration", "MobileApplicationURLs", "Навигационные ссылки мобильного приложения"),
    ("Configuration", "AllowedIncomingShareRequestTypes", "Допустимые типы входящих запросов \"Поделиться\""),
    ("Configuration", "StandaloneConfigurationContent", "Состав автономной конфигурации"),
    ("Configuration", "StandaloneConfigurationRestrictionRoles", "Роли ограничения автономной конфигурации"),
    ("Attribute", "EndOfBasePeriod", "БазовыйПериодКонец"),
    ("CalculationRegister", "EndOfBasePeriod", "БазовыйПериодКонец"),
    ("CalculationRegister", "BaseDimension", "Базовое"),
    ("Attribute", "ReversingEntry", "Сторно"),
    ("CalculationRegister", "ReversingEntry", "Сторно"),
    ("Attribute", "ActionPeriod", "ПериодДействия"),
    ("CalculationRegister", "ActionPeriod", "ПериодДействия"),
    ("ChartOfCalculationTypes", "DisplacingCalculationTypes", "ВытесняющиеВидыРасчета"),
    ("ChartOfCalculationTypes", "Predefined", "Предопределенный"),
    ("Attribute", "HeadTask", "ВедущаяЗадача"),
    ("Attribute", "BegOfActionPeriod", "ПериодДействияНачало"),
    ("Attribute", "EndOfActionPeriod", "ПериодДействияКонец"),
    ("Attribute", "RoutePoint", "ТочкаМаршрута"),
    ("ChartOfCalculationTypes", "LeadingCalculationTypes", "ВедущиеВидыРасчета"),
    ("CalculationRegister", "BegOfActionPeriod", "ПериодДействияНачало"),
    ("Attribute", "Started", "Стартован"),
    ("Attribute", "Completed", "Завершен"),
    ("Attribute", "RegistrationPeriod", "ПериодРегистрации"),
    ("Attribute", "CalculationType", "ВидРасчета"),
    ("Attribute", "Posted", "Проведен"),
    ("Attribute", "ThisNode", "ЭтотУзел"),
    ("Attribute", "SentNo", "НомерОтправленного"),
    ("Attribute", "BusinessProcess", "БизнесПроцесс"),
    ("Attribute", "Number", "Номер"),
    ("Attribute", "Date", "Дата"),
    ("Attribute", "Executed", "Выполнена"),
    ("Attribute", "BegOfBasePeriod", "БазовыйПериодНачало"),
    ("Attribute", "EndOfActionPeriod", "ПериодДействияКонец"),
    ("CalculationRegister", "BegOfBasePeriod", "БазовыйПериодНачало"),
    ("CalculationRegister", "EndOfActionPeriod", "ПериодДействияКонец"),
    ("ChartOfCalculationTypes", "ActionPeriodIsBasic", "ПериодДействияБазовый"),
    ("ChartOfCalculationTypes", "BaseCalculationTypes", "БазовыеВидыРасчета"),
    ("ChartOfCharacteristicTypes", "ValueType", "ТипЗначения"),
    ("ExchangePlan", "ExchangeDate", "ДатаОбмена"),
    ("ExchangePlan", "ReceivedNo", "НомерПринятого"),
    ("Task", "Executed", "Выполнена"),
    ("Attribute", "Recorder", "Регистратор"),
    ("Attribute", "RecordType", "ВидДвижения"),
    ("Attribute", "Active", "Активность"),
    ("Attribute", "Period", "Период"),
    ("Attribute", "Account", "Счет"),
    ("CommonForm", "UsePurposes", "Назначения использования"),
    ("EventSubscription", "Source", "Источник"),
    ("ChartOfAccounts", "Type", "Вид"),
    ("Table", "DefaultObjectForm", "Основная форма объекта"),
    ("Table", "DefaultListForm", "Основная форма списка"),
    ("Table", "DefaultChoiceForm", "Основная форма выбора"),
    ("Table", "DefaultRecordForm", "Основная форма записи"),
    ("Table", "DefaultForm", "Основная форма"),
    ("Table", "DefaultFolderForm", "Основная форма группы"),
    ("Table", "DefaultFolderChoiceForm", "Основная форма выб. группы"),
    ("Table", "DefaultSaveForm", "Основная форма сохранения"),
    ("Table", "DefaultLoadForm", "Основная форма загрузки"),
    ("Table", "AuxiliaryForm", "Дополнительная форма"),
    ("Table", "AuxiliaryObjectForm", "Дополнительная форма объекта"),
    ("Table", "AuxiliaryListForm", "Дополнительная форма списка"),
    ("Table", "AuxiliaryChoiceForm", "Дополнительная форма выбора"),
    ("Table", "AuxiliaryRecordForm", "Дополнительная форма записи"),
    ("Table", "AuxiliaryFolderForm", "Дополнительная форма группы"),
    ("Table", "AuxiliaryFolderChoiceForm", "Дополнительная форма выб. группы"),
    ("Table", "AuxiliarySaveForm", "Дополнительная форма сохранения"),
    ("Table", "AuxiliaryLoadForm", "Дополнительная форма загрузки"),
    ("StandardTabularSection", "Predefined", "Предопределенное"),
    ("Attribute", "TurnoversOnly", "ТолькоОбороты"),
    ("Attribute", "OffBalance", "Забалансовый"),
    ("Attribute", "ExtDimensionType", "ВидСубконто"),
    ("ChartOfAccounts", "ExtDimensionTypes", "ВидыСубконто"),
    ("ChartOfAccounts", "StandardTabularSections", "Стандартные табличные части"),
    ("ChartOfCalculationTypes", "StandardTabularSections", "Стандартные табличные части"),
    ("Attribute", "Description", "Наименование"),
    ("Attribute", "BinaryDataStorageLocationUseField", "Поле использования хранения в хранилище двоичных данных"),
    ("Resource", "BinaryDataStorageLocationUseField", "Поле использования хранения в хранилище двоичных данных"),
    ("Attribute", "BinaryDataStorageLocationUse", "Использование хранения в хранилище двоичных данных"),
    ("Resource", "BinaryDataStorageLocationUse", "Использование хранения в хранилище двоичных данных"),
    ("Catalog", "Owners", "Владельцы"),
    ("Document", "Numerator", "Нумератор"),
    ("FunctionalOption", "Location", "Хранение"),
    ("Dimension", "RegisterRecordsMap", "Соответствие реквизитам движений"),
    ("Dimension", "DocumentMap", "Соответствие реквизитам документов"),
    ("Column", "References", "Ссылки"),
    ("CommonAttribute", "DataSeparationUse", "Использование разделения данных"),
    ("CommonAttribute", "DataSeparationValue", "Значение разделения данных"),
    ("CommonAttribute", "ConditionalSeparation", "Условное разделение"),
    ("CommonAttribute", "DataSeparation", "Разделение данных"),
    ("FunctionalOptionsParameter", "Use", "Использование"),
    ("ExchangePlan", "IncludeConfigurationExtensions", "Включать расширения конфигурации"),
    ("WebSocketClient", "Headers", "Заголовки"),
    ("InformationRegister", "MainFilterOnPeriod", "Основной отбор по периоду"),
    ("InformationRegister", "DefaultRecordForm", "Форма редакт. записи"),
    ("InformationRegister", "AuxiliaryRecordForm", "Доп. форма редакт. записи"),
    ("ExternalDataSource", "DefaultRecordForm", "Основная форма записи"),
    ("ExternalDataSource", "AuxiliaryRecordForm", "Дополнительная форма записи"),
    ("Report", "DefaultSettingsForm", "Основная форма настроек"),
    ("Report", "AuxiliarySettingsForm", "Дополнительная форма настроек"),
    ("Report", "DefaultVariantForm", "Основная форма варианта"),
    ("Report", "MainDataCompositionSchema", "Основная схема компоновки данных"),
    ("Report", "SettingsStorage", "Хранилище настроек"),
    ("Report", "VariantsStorage", "Хранилище вариантов"),
    ("DocumentJournal", "RegisteredDocuments", "Регистрируемые документы"),
    ("Sequence", "Documents", "Документы, входящие в последовательность"),
    ("Sequence", "RegisterRecords", "Движения, влияющие на последовательность"),
    ("WebService", "XDTOReturningValueType", "Тип возвращаемого значения"),
    ("InformationRegister", "WriteMode", "Режим записи"),
    ("Dimension", "UseInTotals", "Использование в итогах"),
    ("AccumulationRegister", "RegisterType", "Вид регистра"),
    ("AccountingRegister", "RegisterType", "Вид регистра"),
    ("AccountingRegister", "AccountingFlag", "Признак учета"),
    ("AccountingRegister", "ExtDimensionAccountingFlag", "Признак учета субконто"),
    ("ChartOfCharacteristicTypes", "CharacteristicExtValues", "Дополнительные значения характеристик"),
    ("AccountingRegister", "ChartOfAccounts", "План счетов"),
    ("CalculationRegister", "ChartOfCalculationTypes", "План видов расчета"),
    ("CalculationRegister", "ScheduleDate", "Дата графика"),
    ("CalculationRegister", "ScheduleValue", "Значение графика"),
    ("CalculationRegister", "ScheduleLink", "Связь с графиком"),
    ("BusinessProcess", "Task", "Задачи"),
    ("Task", "AddressingDimension", "Измерение адресации"),
    ("Task", "MainAddressingAttribute", "Основной реквизит адресации"),
    ("Task", "Addressing", "Адресация"),
    ("Task", "CurrentPerformer", "Текущий исполнитель"),
    ("Table", "TableDataType", "Тип данных таблицы внешнего источника данных"),
    ("Attribute", "Predefined", "Предопределенный"),
    ("Attribute", "Order", "Порядок"),
    ("Attribute", "Ref", "Ссылка"),
    ("Attribute", "Code", "Код"),
    ("Attribute", "DeletionMark", "ПометкаУдаления"),
    ("Attribute", "IsFolder", "ЭтоГруппа"),
    ("Attribute", "Parent", "Родитель"),
    ("Attribute", "LineNumber", "НомерСтроки"),
    ("CommonAttribute", "Content", "Состав"),
    ("FunctionalOption", "Content", "Состав"),
    ("WebService", "XDTOPackages", "Пакеты XDTO"),
    ("CommonCommand", "CommandParameterType", "Тип параметра команды"),
    ("CommonCommand", "Group", "Группа"),
    ("CommonCommand", "Type", "Тип параметра команды"),
    ("CommonAttribute", "ChoiceParameters", "Параметры выбора"),
    ("Constant", "ChoiceParameters", "Параметры выбора"),
    ("CommonCommand", "Shortcut", "Сочетание клавиш"),
    ("Attribute", "Type", "Тип"),
    ("CommonAttribute", "Type", "Тип"),
    ("Constant", "Type", "Тип"),
    ("DefinedType", "Type", "Тип"),
    ("FilterCriterion", "Type", "Тип"),
    ("SessionParameter", "Type", "Тип"),
    ("CommonForm", "Value", "Назначения использования"),
    ("EventSubscription", "Event", "Событие"),
    ("StyleItem", "Type", "Вид"),
    ("AccountingRegister", "Correspondence", "Корреспонденция"),
    ("AccountingRegister", "Balance", "Балансовый"),
    ("Resource", "Balance", "Балансовый"),
    ("Attribute", "Balance", "Балансовый"),
    ("Attribute", "BaseDimension", "Базовое"),
    ("Dimension", "Balance", "Балансовый"),
    ("Dimension", "BaseDimension", "Базовое"),
    ("Attribute", "ExtendedPresentation", "Расширенное представление"),
    ("CommonForm", "ExtendedPresentation", "Расширенное представление"),
    ("Constant", "ExtendedPresentation", "Расширенное представление"),
    ("Form", "ExtendedPresentation", "Расширенное представление"),
    ("Operation", "Nillable", "Возможно пустое значение"),
    ("Operation", "TransferDirection", "Направление передачи"),
    ("Operation", "XDTOValueType", "Тип значения"),
    ("Operation", "ProcedureName", "Имя процедуры"),
    ("Operation", "Transactioned", "В транзакции"),
    ("Operation", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("Parameter", "Nillable", "Возможно пустое значение"),
    ("Parameter", "TransferDirection", "Направление передачи"),
    ("Parameter", "XDTOValueType", "Тип значения"),
    ("Method", "Handler", "Обработчик"),
    ("Method", "HTTPMethod", "HTTP-метод"),
    ("URLTemplate", "Template", "Шаблон"),
    ("IntegrationServiceChannel", "ExternalIntegrationServiceChannelName", "Имя канала внешнего сервиса интеграции"),
    ("IntegrationServiceChannel", "MessageDirection", "Направление сообщения"),
    ("IntegrationServiceChannel", "ReceiveMessageProcessing", "Обработчик получения сообщения"),
    ("IntegrationServiceChannel", "Transactioned", "В транзакции"),
    ("AccountingRegister", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("AccountingRegister", "EnableTotalsSplitting", "Разрешить разделение итогов"),
    ("AccountingRegister", "Explanation", "Пояснение"),
    ("AccountingRegister", "ExtendedListPresentation", "Расширенное представление списка"),
    ("AccountingRegister", "FullTextSearch", "Полнотекстовый поиск"),
    ("AccountingRegister", "IncludeHelpInContents", "Включать в содержание справки"),
    ("AccountingRegister", "ListPresentation", "Представление списка"),
    ("AccountingRegister", "PeriodAdjustmentLength", "Длина уточнения периода"),
    ("AccountingRegister", "UseStandardCommands", "Использовать стандартные команды"),
    ("AccumulationRegister", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("AccumulationRegister", "EnableTotalsSplitting", "Разрешить разделение итогов"),
    ("AccumulationRegister", "Explanation", "Пояснение"),
    ("AccumulationRegister", "ExtendedListPresentation", "Расширенное представление списка"),
    ("AccumulationRegister", "FullTextSearch", "Полнотекстовый поиск"),
    ("AccumulationRegister", "IncludeHelpInContents", "Включать в содержание справки"),
    ("AccumulationRegister", "ListPresentation", "Представление списка"),
    ("AccumulationRegister", "UseStandardCommands", "Использовать стандартные команды"),
    ("Attribute", "ChoiceForm", "ФормаВыбора"),
    ("Attribute", "ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("Attribute", "ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("Attribute", "ChoiceParameters", "ПараметрыВыбора"),
    ("Attribute", "CreateOnInput", "СозданиеПриВводе"),
    ("Attribute", "DataHistory", "ИсторияДанных"),
    ("Attribute", "EditFormat", "ФорматРедактирования"),
    ("Attribute", "ExtendedEdit", "РасширенноеРедактирование"),
    ("Attribute", "FillChecking", "ПроверкаЗаполнения"),
    ("Attribute", "FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("Attribute", "FillValue", "ЗначениеЗаполнения"),
    ("Attribute", "Format", "Формат"),
    ("Attribute", "FullTextSearch", "ПолнотекстовыйПоиск"),
    ("Attribute", "LinkByType", "СвязьПоТипу"),
    ("Attribute", "MarkNegatives", "ВыделятьОтрицательные"),
    ("Attribute", "Mask", "Маска"),
    ("Attribute", "MaxValue", "МаксимальноеЗначение"),
    ("Attribute", "MinValue", "МинимальноеЗначение"),
    ("Attribute", "MultiLine", "МногострочныйРежим"),
    ("Attribute", "PasswordMode", "РежимПароля"),
    ("Attribute", "QuickChoice", "БыстрыйВыбор"),
    ("Attribute", "ToolTip", "Подсказка"),
    ("Attribute", "TypeReductionMode", "РежимСокращенияТипа"),
    ("Bot", "Picture", "Картинка"),
    ("Bot", "Predefined", "Предопределенный"),
    ("BusinessProcess", "Autonumbering", "Автонумерация"),
    ("BusinessProcess", "CheckUnique", "Контроль уникальности"),
    ("BusinessProcess", "ChoiceDataGetModeOnInputByString", "Режим получения данных выбора при вводе по строке"),
    ("BusinessProcess", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("BusinessProcess", "CreateOnInput", "Создание при вводе"),
    ("BusinessProcess", "CreateTaskInPrivilegedMode", "Прив. режим при создании задач"),
    ("BusinessProcess", "DataHistory", "История данных"),
    ("BusinessProcess", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("BusinessProcess", "EditType", "Способ редактирования"),
    ("BusinessProcess", "ExecuteAfterWriteDataHistoryVersionProcessing", "Выполнять обработку после записи версии истории данных"),
    ("BusinessProcess", "Explanation", "Пояснение"),
    ("BusinessProcess", "ExtendedListPresentation", "Расширенное представление списка"),
    ("BusinessProcess", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("BusinessProcess", "FullTextSearch", "Полнотекстовый поиск"),
    ("BusinessProcess", "FullTextSearchOnInputByString", "Полнотекстовый поиск при вводе по строке"),
    ("BusinessProcess", "IncludeHelpInContents", "Включать в содержание справки"),
    ("BusinessProcess", "ListPresentation", "Представление списка"),
    ("BusinessProcess", "NumberAllowedLength", "Допустимая длина номера"),
    ("BusinessProcess", "NumberLength", "Длина номера"),
    ("BusinessProcess", "NumberPeriodicity", "Периодичность"),
    ("BusinessProcess", "NumberType", "Тип номера"),
    ("BusinessProcess", "ObjectPresentation", "Представление объекта"),
    ("BusinessProcess", "SearchStringModeOnInputByString", "Способ поиска строки при вводе по строке"),
    ("BusinessProcess", "UpdateDataHistoryImmediatelyAfterWrite", "Обновлять историю данных сразу после записи"),
    ("BusinessProcess", "UseStandardCommands", "Использовать стандартные команды"),
    ("CalculationRegister", "BasePeriod", "Базовый период"),
    ("CalculationRegister", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("CalculationRegister", "Explanation", "Пояснение"),
    ("CalculationRegister", "ExtendedListPresentation", "Расширенное представление списка"),
    ("CalculationRegister", "FullTextSearch", "Полнотекстовый поиск"),
    ("CalculationRegister", "IncludeHelpInContents", "Включать в содержание справки"),
    ("CalculationRegister", "ListPresentation", "Представление списка"),
    ("CalculationRegister", "Periodicity", "Периодичность"),
    ("CalculationRegister", "UseStandardCommands", "Использовать стандартные команды"),
    ("Catalog", "Autonumbering", "Автонумерация"),
    ("Catalog", "CheckUnique", "Контроль уникальности"),
    ("Catalog", "ChoiceDataGetModeOnInputByString", "Режим получения данных выбора при вводе по строке"),
    ("Catalog", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("Catalog", "ChoiceMode", "Способ выбора"),
    ("Catalog", "CodeAllowedLength", "Допустимая длина кода"),
    ("Catalog", "CodeLength", "Длина кода"),
    ("Catalog", "CodeSeries", "Серии кодов"),
    ("Catalog", "CodeType", "Тип кода"),
    ("Catalog", "CreateOnInput", "Создание при вводе"),
    ("Catalog", "DataHistory", "История данных"),
    ("Catalog", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("Catalog", "DefaultPresentation", "Основное представление"),
    ("Catalog", "DescriptionLength", "Длина наименования"),
    ("Catalog", "EditType", "Способ редактирования"),
    ("Catalog", "ExecuteAfterWriteDataHistoryVersionProcessing", "Выполнять обработку после записи версии истории данных"),
    ("Catalog", "Explanation", "Пояснение"),
    ("Catalog", "ExtendedListPresentation", "Расширенное представление списка"),
    ("Catalog", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("Catalog", "FoldersOnTop", "Размещать группы сверху"),
    ("Catalog", "FullTextSearch", "Полнотекстовый поиск"),
    ("Catalog", "FullTextSearchOnInputByString", "Полнотекстовый поиск при вводе по строке"),
    ("Catalog", "Hierarchical", "Иерархический"),
    ("Catalog", "HierarchyType", "Вид иерархии"),
    ("Catalog", "IncludeHelpInContents", "Включать в содержание справки"),
    ("Catalog", "LevelCount", "Количество уровней"),
    ("Catalog", "LimitLevelCount", "Ограничивать кол-во уровней"),
    ("Catalog", "ListPresentation", "Представление списка"),
    ("Catalog", "ObjectPresentation", "Представление объекта"),
    ("Catalog", "PredefinedDataUpdate", "Обновление предопределенных данных"),
    ("Catalog", "QuickChoice", "Быстрый выбор"),
    ("Catalog", "SearchStringModeOnInputByString", "Способ поиска строки при вводе по строке"),
    ("Catalog", "SubordinationUse", "Использование подчинения"),
    ("Catalog", "UpdateDataHistoryImmediatelyAfterWrite", "Обновлять историю данных сразу после записи"),
    ("Catalog", "UseStandardCommands", "Использовать стандартные команды"),
    ("ChartOfAccounts", "AutoOrderByCode", "Автопорядок по коду"),
    ("ChartOfAccounts", "CheckUnique", "Контроль уникальности"),
    ("ChartOfAccounts", "ChoiceDataGetModeOnInputByString", "Режим получения данных выбора при вводе по строке"),
    ("ChartOfAccounts", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("ChartOfAccounts", "ChoiceMode", "Способ выбора"),
    ("ChartOfAccounts", "CodeLength", "Длина кода"),
    ("ChartOfAccounts", "CodeMask", "Маска кода"),
    ("ChartOfAccounts", "CodeSeries", "Серии кодов"),
    ("ChartOfAccounts", "CreateOnInput", "Создание при вводе"),
    ("ChartOfAccounts", "DataHistory", "История данных"),
    ("ChartOfAccounts", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("ChartOfAccounts", "DefaultPresentation", "Основное представление"),
    ("ChartOfAccounts", "DescriptionLength", "Длина наименования"),
    ("ChartOfAccounts", "EditType", "Способ редактирования"),
    ("ChartOfAccounts", "ExecuteAfterWriteDataHistoryVersionProcessing", "Выполнять обработку после записи версии истории данных"),
    ("ChartOfAccounts", "Explanation", "Пояснение"),
    ("ChartOfAccounts", "ExtendedListPresentation", "Расширенное представление списка"),
    ("ChartOfAccounts", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("ChartOfAccounts", "FullTextSearch", "Полнотекстовый поиск"),
    ("ChartOfAccounts", "FullTextSearchOnInputByString", "Полнотекстовый поиск при вводе по строке"),
    ("ChartOfAccounts", "IncludeHelpInContents", "Включать в содержание справки"),
    ("ChartOfAccounts", "ListPresentation", "Представление списка"),
    ("ChartOfAccounts", "MaxExtDimensionCount", "Макс. количество субконто"),
    ("ChartOfAccounts", "ObjectPresentation", "Представление объекта"),
    ("ChartOfAccounts", "OrderLength", "Длина порядка"),
    ("ChartOfAccounts", "PredefinedDataUpdate", "Обновление предопределенных данных"),
    ("ChartOfAccounts", "QuickChoice", "Быстрый выбор"),
    ("ChartOfAccounts", "SearchStringModeOnInputByString", "Способ поиска строки при вводе по строке"),
    ("ChartOfAccounts", "UpdateDataHistoryImmediatelyAfterWrite", "Обновлять историю данных сразу после записи"),
    ("ChartOfAccounts", "UseStandardCommands", "Использовать стандартные команды"),
    ("ChartOfCalculationTypes", "ActionPeriodUse", "Использует период действия"),
    ("ChartOfCalculationTypes", "ChoiceDataGetModeOnInputByString", "Режим получения данных выбора при вводе по строке"),
    ("ChartOfCalculationTypes", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("ChartOfCalculationTypes", "ChoiceMode", "Способ выбора"),
    ("ChartOfCalculationTypes", "CodeAllowedLength", "Допустимая длина кода"),
    ("ChartOfCalculationTypes", "CodeLength", "Длина кода"),
    ("ChartOfCalculationTypes", "CodeType", "Тип кода"),
    ("ChartOfCalculationTypes", "CreateOnInput", "Создание при вводе"),
    ("ChartOfCalculationTypes", "DataHistory", "История данных"),
    ("ChartOfCalculationTypes", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("ChartOfCalculationTypes", "DefaultPresentation", "Основное представление"),
    ("ChartOfCalculationTypes", "DependenceOnCalculationTypes", "Зависимость от базы"),
    ("ChartOfCalculationTypes", "DescriptionLength", "Длина наименования"),
    ("ChartOfCalculationTypes", "EditType", "Способ редактирования"),
    ("ChartOfCalculationTypes", "ExecuteAfterWriteDataHistoryVersionProcessing", "Выполнять обработку после записи версии истории данных"),
    ("ChartOfCalculationTypes", "Explanation", "Пояснение"),
    ("ChartOfCalculationTypes", "ExtendedListPresentation", "Расширенное представление списка"),
    ("ChartOfCalculationTypes", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("ChartOfCalculationTypes", "FullTextSearch", "Полнотекстовый поиск"),
    ("ChartOfCalculationTypes", "FullTextSearchOnInputByString", "Полнотекстовый поиск при вводе по строке"),
    ("ChartOfCalculationTypes", "IncludeHelpInContents", "Включать в содержание справки"),
    ("ChartOfCalculationTypes", "ListPresentation", "Представление списка"),
    ("ChartOfCalculationTypes", "ObjectPresentation", "Представление объекта"),
    ("ChartOfCalculationTypes", "PredefinedDataUpdate", "Обновление предопределенных данных"),
    ("ChartOfCalculationTypes", "QuickChoice", "Быстрый выбор"),
    ("ChartOfCalculationTypes", "SearchStringModeOnInputByString", "Способ поиска строки при вводе по строке"),
    ("ChartOfCalculationTypes", "UpdateDataHistoryImmediatelyAfterWrite", "Обновлять историю данных сразу после записи"),
    ("ChartOfCalculationTypes", "UseStandardCommands", "Использовать стандартные команды"),
    ("ChartOfCharacteristicTypes", "Autonumbering", "Автонумерация"),
    ("ChartOfCharacteristicTypes", "CheckUnique", "Контроль уникальности"),
    ("ChartOfCharacteristicTypes", "ChoiceDataGetModeOnInputByString", "Режим получения данных выбора при вводе по строке"),
    ("ChartOfCharacteristicTypes", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("ChartOfCharacteristicTypes", "ChoiceMode", "Способ выбора"),
    ("ChartOfCharacteristicTypes", "CodeAllowedLength", "Допустимая длина кода"),
    ("ChartOfCharacteristicTypes", "CodeLength", "Длина кода"),
    ("ChartOfCharacteristicTypes", "CodeSeries", "Серии кодов"),
    ("ChartOfCharacteristicTypes", "CreateOnInput", "Создание при вводе"),
    ("ChartOfCharacteristicTypes", "DataHistory", "История данных"),
    ("ChartOfCharacteristicTypes", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("ChartOfCharacteristicTypes", "DefaultPresentation", "Основное представление"),
    ("ChartOfCharacteristicTypes", "DescriptionLength", "Длина наименования"),
    ("ChartOfCharacteristicTypes", "EditType", "Способ редактирования"),
    ("ChartOfCharacteristicTypes", "ExecuteAfterWriteDataHistoryVersionProcessing", "Выполнять обработку после записи версии истории данных"),
    ("ChartOfCharacteristicTypes", "Explanation", "Пояснение"),
    ("ChartOfCharacteristicTypes", "ExtendedListPresentation", "Расширенное представление списка"),
    ("ChartOfCharacteristicTypes", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("ChartOfCharacteristicTypes", "FoldersOnTop", "Размещать группы сверху"),
    ("ChartOfCharacteristicTypes", "FullTextSearch", "Полнотекстовый поиск"),
    ("ChartOfCharacteristicTypes", "FullTextSearchOnInputByString", "Полнотекстовый поиск при вводе по строке"),
    ("ChartOfCharacteristicTypes", "Hierarchical", "Иерархический"),
    ("ChartOfCharacteristicTypes", "IncludeHelpInContents", "Включать в содержание справки"),
    ("ChartOfCharacteristicTypes", "ListPresentation", "Представление списка"),
    ("ChartOfCharacteristicTypes", "ObjectPresentation", "Представление объекта"),
    ("ChartOfCharacteristicTypes", "PredefinedDataUpdate", "Обновление предопределенных данных"),
    ("ChartOfCharacteristicTypes", "QuickChoice", "Быстрый выбор"),
    ("ChartOfCharacteristicTypes", "SearchStringModeOnInputByString", "Способ поиска строки при вводе по строке"),
    ("ChartOfCharacteristicTypes", "UpdateDataHistoryImmediatelyAfterWrite", "Обновлять историю данных сразу после записи"),
    ("ChartOfCharacteristicTypes", "UseStandardCommands", "Использовать стандартные команды"),
    ("Command", "CommandParameterType", "Тип параметра команды"),
    ("Command", "Group", "Группа"),
    ("Command", "ModifiesData", "Изменяет данные"),
    ("Command", "OnMainServerUnavalableBehavior", "Поведение при недоступности основного сервера"),
    ("Command", "ParameterUseMode", "Режим использования параметра"),
    ("Command", "Picture", "Картинка"),
    ("Command", "Representation", "Отображение"),
    ("Command", "Shortcut", "Сочетание клавиш"),
    ("Command", "ToolTip", "Подсказка"),
    ("CommandGroup", "Category", "Категория"),
    ("CommandGroup", "Picture", "Картинка"),
    ("CommandGroup", "Representation", "Отображение"),
    ("CommandGroup", "ToolTip", "Подсказка"),
    ("CommonAttribute", "AuthenticationSeparation", "Разделение аутентификации"),
    ("CommonAttribute", "AutoUse", "Автоиспользование"),
    ("CommonAttribute", "ChoiceFoldersAndItems", "Выбор групп и элементов"),
    ("CommonAttribute", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("CommonAttribute", "ConfigurationExtensionsSeparation", "Разделение расширений конфигурации"),
    ("CommonAttribute", "CreateOnInput", "Создание при вводе"),
    ("CommonAttribute", "DataHistory", "История данных"),
    ("CommonAttribute", "EditFormat", "Формат редактирования"),
    ("CommonAttribute", "ExtendedEdit", "Расширенное редактирование"),
    ("CommonAttribute", "FillChecking", "Проверка заполнения"),
    ("CommonAttribute", "FillFromFillingValue", "Заполнять из данных заполнения"),
    ("CommonAttribute", "FillValue", "Значение заполнения"),
    ("CommonAttribute", "Format", "Формат"),
    ("CommonAttribute", "FullTextSearch", "Полнотекстовый поиск"),
    ("CommonAttribute", "Indexing", "Индексировать"),
    ("CommonAttribute", "MarkNegatives", "Выделять отрицательные"),
    ("CommonAttribute", "Mask", "Маска"),
    ("CommonAttribute", "MaxValue", "Максимальное значение"),
    ("CommonAttribute", "MinValue", "Минимальное значение"),
    ("CommonAttribute", "MultiLine", "Многострочный режим"),
    ("CommonAttribute", "PasswordMode", "Режим пароля"),
    ("CommonAttribute", "QuickChoice", "Быстрый выбор"),
    ("CommonAttribute", "SeparatedDataUse", "Использование разделяемых данных"),
    ("CommonAttribute", "ToolTip", "Подсказка"),
    ("CommonAttribute", "UsersSeparation", "Разделение пользователей"),
    ("CommonCommand", "IncludeHelpInContents", "Включать в содержание справки"),
    ("CommonCommand", "ModifiesData", "Изменяет данные"),
    ("CommonCommand", "OnMainServerUnavalableBehavior", "Поведение при недоступности основного сервера"),
    ("CommonCommand", "ParameterUseMode", "Режим использования параметра"),
    ("CommonCommand", "Picture", "Картинка"),
    ("CommonCommand", "Representation", "Отображение"),
    ("CommonCommand", "ToolTip", "Подсказка"),
    ("CommonForm", "Explanation", "Пояснение"),
    ("CommonForm", "ExtendedPresentation", "Расширенное представление"),
    ("CommonForm", "FormType", "Форма"),
    ("CommonForm", "IncludeHelpInContents", "Включать в содержание справки"),
    ("CommonForm", "UsePurposes", "Назначения использования"),
    ("CommonForm", "UseStandardCommands", "Использовать стандартные команды"),
    ("CommonModule", "ClientManagedApplication", "Клиент"),
    ("CommonModule", "ClientOrdinaryApplication", "Клиент (обычное приложение)"),
    ("CommonModule", "ExternalConnection", "Внешнее соединение"),
    ("CommonModule", "Global", "Глобальный"),
    ("CommonModule", "Privileged", "Привилегированный"),
    ("CommonModule", "ReturnValuesReuse", "Повторное использование возвращаемых значений"),
    ("CommonModule", "Server", "Сервер"),
    ("CommonModule", "ServerCall", "Вызов сервера"),
    ("CommonPicture", "AvailabilityForAppearance", "Доступность для оформления"),
    ("CommonPicture", "AvailabilityForChoice", "Доступность для выбора"),
    ("Constant", "ChoiceFoldersAndItems", "Выбор групп и элементов"),
    ("Constant", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("Constant", "DataHistory", "История данных"),
    ("Constant", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("Constant", "EditFormat", "Формат редактирования"),
    ("Constant", "ExecuteAfterWriteDataHistoryVersionProcessing", "Выполнять обработку после записи версии истории данных"),
    ("Constant", "Explanation", "Пояснение"),
    ("Constant", "ExtendedEdit", "Расширенное редактирование"),
    ("Constant", "ExtendedPresentation", "Расширенное представление"),
    ("Constant", "FillChecking", "Проверка заполнения"),
    ("Constant", "Format", "Формат"),
    ("Constant", "MarkNegatives", "Выделять отрицательные"),
    ("Constant", "Mask", "Маска"),
    ("Constant", "MaxValue", "Максимальное значение"),
    ("Constant", "MinValue", "Минимальное значение"),
    ("Constant", "MultiLine", "Многострочный режим"),
    ("Constant", "PasswordMode", "Режим пароля"),
    ("Constant", "QuickChoice", "Быстрый выбор"),
    ("Constant", "ToolTip", "Подсказка"),
    ("Constant", "UpdateDataHistoryImmediatelyAfterWrite", "Обновлять историю данных сразу после записи"),
    ("Constant", "UseStandardCommands", "Использовать стандартные команды"),
    ("DataProcessor", "Explanation", "Пояснение"),
    ("DataProcessor", "ExtendedPresentation", "Расширенное представление"),
    ("DataProcessor", "IncludeHelpInContents", "Включать в содержание справки"),
    ("DataProcessor", "UseStandardCommands", "Использовать стандартные команды"),
    ("DocumentJournal", "Explanation", "Пояснение"),
    ("DocumentJournal", "ExtendedListPresentation", "Расширенное представление списка"),
    ("DocumentJournal", "IncludeHelpInContents", "Включать в содержание справки"),
    ("DocumentJournal", "ListPresentation", "Представление списка"),
    ("DocumentJournal", "UseStandardCommands", "Использовать стандартные команды"),
    ("DocumentNumerator", "CheckUnique", "Контроль уникальности"),
    ("DocumentNumerator", "NumberAllowedLength", "Допустимая длина номера"),
    ("DocumentNumerator", "NumberLength", "Длина номера"),
    ("DocumentNumerator", "NumberPeriodicity", "Периодичность"),
    ("DocumentNumerator", "NumberType", "Тип номера"),
    ("Document", "Autonumbering", "Автонумерация"),
    ("Document", "CheckUnique", "Контроль уникальности"),
    ("Document", "ChoiceDataGetModeOnInputByString", "Режим получения данных выбора при вводе по строке"),
    ("Document", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("Document", "CreateOnInput", "Создание при вводе"),
    ("Document", "DataHistory", "История данных"),
    ("Document", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("Document", "ExecuteAfterWriteDataHistoryVersionProcessing", "Выполнять обработку после записи версии истории данных"),
    ("Document", "Explanation", "Пояснение"),
    ("Document", "ExtendedListPresentation", "Расширенное представление списка"),
    ("Document", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("Document", "FullTextSearch", "Полнотекстовый поиск"),
    ("Document", "FullTextSearchOnInputByString", "Полнотекстовый поиск при вводе по строке"),
    ("Document", "IncludeHelpInContents", "Включать в содержание справки"),
    ("Document", "ListPresentation", "Представление списка"),
    ("Document", "NumberAllowedLength", "Допустимая длина номера"),
    ("Document", "NumberLength", "Длина номера"),
    ("Document", "NumberPeriodicity", "Периодичность"),
    ("Document", "NumberType", "Тип номера"),
    ("Document", "ObjectPresentation", "Представление объекта"),
    ("Document", "PostInPrivilegedMode", "Прив. режим при проведении"),
    ("Document", "Posting", "Проведение"),
    ("Document", "RealTimePosting", "Оперативное проведение"),
    ("Document", "RegisterRecordsDeletion", "Удаление движений"),
    ("Document", "RegisterRecordsWritingOnPost", "Запись движений при проведении"),
    ("Document", "RegisterRecords", "Движения"),
    ("Document", "SearchStringModeOnInputByString", "Способ поиска строки при вводе по строке"),
    ("Document", "SequenceFilling", "Заполнение последовательностей"),
    ("Document", "UnpostInPrivilegedMode", "Прив. режим при отмене проведения"),
    ("Document", "UpdateDataHistoryImmediatelyAfterWrite", "Обновлять историю данных сразу после записи"),
    ("Document", "UseStandardCommands", "Использовать стандартные команды"),
    ("Enum", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("Enum", "ChoiceMode", "Способ выбора"),
    ("Enum", "Explanation", "Пояснение"),
    ("Enum", "ExtendedListPresentation", "Расширенное представление списка"),
    ("Enum", "ListPresentation", "Представление списка"),
    ("Enum", "QuickChoice", "Быстрый выбор"),
    ("Enum", "UseStandardCommands", "Использовать стандартные команды"),
    ("EventSubscription", "Handler", "Обработчик"),
    ("ExchangePlan", "ChoiceDataGetModeOnInputByString", "Режим получения данных выбора при вводе по строке"),
    ("ExchangePlan", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("ExchangePlan", "ChoiceMode", "Способ выбора"),
    ("ExchangePlan", "CodeAllowedLength", "Допустимая длина кода"),
    ("ExchangePlan", "CodeLength", "Длина кода"),
    ("ExchangePlan", "CreateOnInput", "Создание при вводе"),
    ("ExchangePlan", "DataHistory", "История данных"),
    ("ExchangePlan", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("ExchangePlan", "DefaultPresentation", "Основное представление плана обмена"),
    ("ExchangePlan", "DescriptionLength", "Длина наименования"),
    ("ExchangePlan", "DistributedInfoBase", "Распределенная ИБ"),
    ("ExchangePlan", "EditType", "Способ редактирования"),
    ("ExchangePlan", "ExecuteAfterWriteDataHistoryVersionProcessing", "Выполнять обработку после записи версии истории данных"),
    ("ExchangePlan", "Explanation", "Пояснение"),
    ("ExchangePlan", "ExtendedListPresentation", "Расширенное представление списка"),
    ("ExchangePlan", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("ExchangePlan", "FullTextSearch", "Полнотекстовый поиск"),
    ("ExchangePlan", "FullTextSearchOnInputByString", "Полнотекстовый поиск при вводе по строке"),
    ("ExchangePlan", "IncludeHelpInContents", "Включать в содержание справки"),
    ("ExchangePlan", "ListPresentation", "Представление списка"),
    ("ExchangePlan", "ObjectPresentation", "Представление объекта"),
    ("ExchangePlan", "QuickChoice", "Быстрый выбор"),
    ("ExchangePlan", "SearchStringModeOnInputByString", "Способ поиска строки при вводе по строке"),
    ("ExchangePlan", "UpdateDataHistoryImmediatelyAfterWrite", "Обновлять историю данных сразу после записи"),
    ("ExchangePlan", "UseStandardCommands", "Использовать стандартные команды"),
    ("ExternalDataSource", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("FilterCriterion", "Explanation", "Пояснение"),
    ("FilterCriterion", "ExtendedListPresentation", "Расширенное представление списка"),
    ("FilterCriterion", "ListPresentation", "Представление списка"),
    ("FilterCriterion", "UseStandardCommands", "Использовать стандартные команды"),
    ("FunctionalOption", "PrivilegedGetMode", "Привилегированный режим при получении"),
    ("HTTPService", "ReuseSessions", "Повторное использование сеансов"),
    ("HTTPService", "RootURL", "Корневой URL"),
    ("HTTPService", "SessionMaxAge", "Время жизни сеанса"),
    ("InformationRegister", "DataHistory", "История данных"),
    ("InformationRegister", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("InformationRegister", "EditType", "Способ редактирования"),
    ("InformationRegister", "EnableTotalsSliceFirst", "Разрешить итоги: срез первых"),
    ("InformationRegister", "EnableTotalsSliceLast", "Разрешить итоги: срез последних"),
    ("InformationRegister", "ExecuteAfterWriteDataHistoryVersionProcessing", "Выполнять обработку после записи версии истории данных"),
    ("InformationRegister", "Explanation", "Пояснение"),
    ("InformationRegister", "ExtendedListPresentation", "Расширенное представление списка"),
    ("InformationRegister", "ExtendedRecordPresentation", "Расширенное представление записи"),
    ("InformationRegister", "FullTextSearch", "Полнотекстовый поиск"),
    ("InformationRegister", "IncludeHelpInContents", "Включать в содержание справки"),
    ("InformationRegister", "InformationRegisterPeriodicity", "Периодичность"),
    ("InformationRegister", "ListPresentation", "Представление списка"),
    ("InformationRegister", "RecordPresentation", "Представление записи"),
    ("InformationRegister", "UpdateDataHistoryImmediatelyAfterWrite", "Обновлять историю данных сразу после записи"),
    ("InformationRegister", "UseStandardCommands", "Использовать стандартные команды"),
    ("IntegrationService", "ExternalIntegrationServiceAddress", "Адрес внешнего сервиса интеграции"),
    ("Report", "Explanation", "Пояснение"),
    ("Report", "ExtendedPresentation", "Расширенное представление"),
    ("Report", "IncludeHelpInContents", "Включать в содержание справки"),
    ("Report", "UseStandardCommands", "Использовать стандартные команды"),
    ("ScheduledJob", "Description", "Наименование"),
    ("ScheduledJob", "Key", "Ключ"),
    ("ScheduledJob", "MethodName", "Имя метода"),
    ("ScheduledJob", "Predefined", "Предопределенное"),
    ("ScheduledJob", "RestartCountOnFailure", "Количество повторов при аварийном завершении"),
    ("ScheduledJob", "RestartIntervalOnFailure", "Интервал повтора при аварийном завершении"),
    ("ScheduledJob", "Use", "Использование"),
    ("Sequence", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("Sequence", "MoveBoundaryOnPosting", "Перемещение границы при проведении"),
    ("Subsystem", "Explanation", "Пояснение"),
    ("Subsystem", "IncludeHelpInContents", "Включать в содержание справки"),
    ("Subsystem", "IncludeInCommandInterface", "Включать в командный интерфейс"),
    ("Subsystem", "Picture", "Картинка"),
    ("Subsystem", "UseOneCommand", "Подсистема с одной командой"),
    ("Task", "Autonumbering", "Автонумерация"),
    ("Task", "CheckUnique", "Контроль уникальности"),
    ("Task", "ChoiceDataGetModeOnInputByString", "Режим получения данных выбора при вводе по строке"),
    ("Task", "ChoiceHistoryOnInput", "История выбора при вводе"),
    ("Task", "CreateOnInput", "Создание при вводе"),
    ("Task", "DataHistory", "История данных"),
    ("Task", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("Task", "DefaultPresentation", "Основное представление"),
    ("Task", "DescriptionLength", "Длина наименования"),
    ("Task", "EditType", "Способ редактирования"),
    ("Task", "ExecuteAfterWriteDataHistoryVersionProcessing", "Выполнять обработку после записи версии истории данных"),
    ("Task", "Explanation", "Пояснение"),
    ("Task", "ExtendedListPresentation", "Расширенное представление списка"),
    ("Task", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("Task", "FullTextSearch", "Полнотекстовый поиск"),
    ("Task", "FullTextSearchOnInputByString", "Полнотекстовый поиск при вводе по строке"),
    ("Task", "IncludeHelpInContents", "Включать в содержание справки"),
    ("Task", "ListPresentation", "Представление списка"),
    ("Task", "NumberAllowedLength", "Допустимая длина номера"),
    ("Task", "NumberLength", "Длина номера"),
    ("Task", "NumberType", "Тип номера"),
    ("Task", "ObjectPresentation", "Представление объекта"),
    ("Task", "SearchStringModeOnInputByString", "Способ поиска строки при вводе по строке"),
    ("Task", "TaskNumberAutoPrefix", "Авто префикс"),
    ("Task", "UpdateDataHistoryImmediatelyAfterWrite", "Обновлять историю данных сразу после записи"),
    ("Task", "UseStandardCommands", "Использовать стандартные команды"),
    ("WSReference", "LocationURL", "URL источника"),
    ("WebService", "DescriptorFileName", "Имя файла публикации"),
    ("WebService", "Namespace", "URI пространства имен"),
    ("WebService", "ReuseSessions", "Повторное использование сеансов"),
    ("WebService", "SessionMaxAge", "Время жизни сеанса"),
    ("WebSocketClient", "AutoConnect", "Подключать автоматически"),
    ("WebSocketClient", "Password", "Пароль"),
    ("WebSocketClient", "Predefined", "Предопределенный"),
    ("WebSocketClient", "ServerURL", "URL сервера"),
    ("WebSocketClient", "Timeout", "Таймаут (секунд)"),
    ("WebSocketClient", "UseOSAuthentication", "Использовать аутентификацию ОС"),
    ("WebSocketClient", "UseOSProxy", "Использовать прокси ОС"),
    ("WebSocketClient", "User", "Пользователь"),
    ("XDTOPackage", "Namespace", "URI пространства имен"),
    ("DataProcessor", "ExtendedPresentation", "Расширенное представление"),
    ("Report", "ExtendedPresentation", "Расширенное представление"),
    ("Interface", "Switchable", "Переключаемый"),
    ("Language", "LanguageCode", "Код языка"),
    ("IntegrationService", "ExternalIntegrationServiceChannelName", "Имя канала внешнего сервиса интеграции"),
    ("IntegrationService", "MessageDirection", "Направление сообщения"),
    ("IntegrationService", "ReceiveMessageProcessing", "Обработчик получения сообщения"),
    ("IntegrationService", "Transactioned", "В транзакции"),
    ("WebService", "Nillable", "Возможно пустое значение"),
    ("WebService", "TransferDirection", "Направление передачи"),
    ("WebService", "XDTOValueType", "Тип значения"),
    ("WebService", "ProcedureName", "Имя процедуры"),
    ("WebService", "Transactioned", "В транзакции"),
    ("WebService", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("HTTPService", "Handler", "Обработчик"),
    ("HTTPService", "Template", "Шаблон"),
    ("HTTPService", "HTTPMethod", "HTTP-метод"),
    ("Table", "UnfilledParentValue", "Значение незаполненного родителя"),
    ("DimensionTable", "UnfilledParentValue", "Значение незаполненного родителя"),
    ("Table", "NameInDataSource", "Имя в источнике данных"),
    ("Table", "ExpressionInDataSource", "Выражение в источнике данных"),
    ("Table", "ReadOnly", "Только чтение"),
    ("Table", "TableType", "Вид таблицы"),
    ("Table", "DataLockControlMode", "Режим управления блокировкой данных"),
    ("Table", "TransactionsIsolationLevel", "Уровень изоляции транзакций"),
    ("Table", "UseStandardCommands", "Использовать стандартные команды"),
    ("Table", "Explanation", "Пояснение"),
    ("Table", "ObjectPresentation", "Представление объекта"),
    ("Table", "ListPresentation", "Представление списка"),
    ("Table", "RecordPresentation", "Представление записи"),
    ("Table", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("Table", "ExtendedListPresentation", "Расширенное представление списка"),
    ("Table", "ExtendedRecordPresentation", "Расширенное представление записи"),
    ("Table", "DefaultObjectForm", "Основная форма объекта"),
    ("Table", "DefaultRecordForm", "Основная форма записи"),
    ("Table", "DefaultListForm", "Основная форма списка"),
    ("Table", "DefaultChoiceForm", "Основная форма выбора"),
    ("Table", "DefaultRecordAddForm", "Дополнительная форма записи"),
    ("Table", "KeyFields", "Поля ключа"),
    ("Table", "DataLockFields", "Поля блокировки данных"),
    ("Table", "InputByString", "Ввод по строке"),
    ("Table", "BasedOn", "Вводится на основании"),
    ("Table", "EditType", "Способ редактирования"),
    ("Table", "ChoiceDataGetModeOnInputByString", "Режим получения данных выбора при вводе по строке"),
    ("Table", "SearchStringModeOnInputByString", "Способ поиска строки при вводе по строке"),
    ("Table", "ParentField", "Поле родителя"),
    ("Table", "PresentationField", "Поле представления"),
    ("Table", "DataVersionField", "Поле версии данных"),
    ("Cube", "NameInDataSource", "Имя в источнике данных"),
    ("Cube", "ExpressionInDataSource", "Выражение в источнике данных"),
    ("Cube", "UseStandardCommands", "Использовать стандартные команды"),
    ("Cube", "Explanation", "Пояснение"),
    ("Cube", "ObjectPresentation", "Представление объекта"),
    ("Cube", "ListPresentation", "Представление списка"),
    ("Cube", "RecordPresentation", "Представление записи"),
    ("Cube", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("Cube", "ExtendedListPresentation", "Расширенное представление списка"),
    ("Cube", "ExtendedRecordPresentation", "Расширенное представление записи"),
    ("Cube", "DefaultObjectForm", "Основная форма объекта"),
    ("Cube", "DefaultRecordForm", "Основная форма записи"),
    ("Cube", "DefaultListForm", "Основная форма списка"),
    ("Cube", "DefaultChoiceForm", "Основная форма выбора"),
    ("Cube", "DefaultRecordAddForm", "Дополнительная форма записи"),
    ("DimensionTable", "NameInDataSource", "Имя в источнике данных"),
    ("DimensionTable", "ExpressionInDataSource", "Выражение в источнике данных"),
    ("DimensionTable", "HierarchyNameInDataSource", "Имя иерархии в источнике данных"),
    ("DimensionTable", "LevelNumber", "Номер уровня"),
    ("DimensionTable", "Hierarchical", "Иерархическая"),
    ("DimensionTable", "UseStandardCommands", "Использовать стандартные команды"),
    ("DimensionTable", "Explanation", "Пояснение"),
    ("DimensionTable", "ObjectPresentation", "Представление объекта"),
    ("DimensionTable", "ListPresentation", "Представление списка"),
    ("DimensionTable", "ExtendedObjectPresentation", "Расширенное представление объекта"),
    ("DimensionTable", "ExtendedListPresentation", "Расширенное представление списка"),
    ("DimensionTable", "DefaultObjectForm", "Основная форма объекта"),
    ("DimensionTable", "DefaultListForm", "Основная форма списка"),
    ("DimensionTable", "DefaultChoiceForm", "Основная форма выбора"),
    ("DimensionTable", "KeyFields", "Поля ключа"),
    ("DimensionTable", "DataLockFields", "Поля блокировки данных"),
    ("DimensionTable", "InputByString", "Ввод по строке"),
    ("DimensionTable", "BasedOn", "Вводится на основании"),
    ("DimensionTable", "EditType", "Способ редактирования"),
    ("DimensionTable", "PresentationField", "Поле представления"),
    ("DimensionTable", "DataVersionField", "Поле версии данных"),
    ("Field", "NameInDataSource", "Имя в источнике данных"),
    ("Field", "ReadOnly", "Только чтение"),
    ("Field", "AllowNull", "Разрешить Null"),
    ("Function", "NameInDataSource", "Имя в источнике данных"),
    ("Function", "ReturnValue", "Возвращает значение"),
    ("Function", "ExpressionInDataSource", "Выражение в источнике данных"),
];

/// Names the matrices do not carry, by tag alone: mostly the object names
/// of standard attributes (`Parent` -> `Родитель`).
#[rustfmt::skip]
const NAMES: &[(&str, &str)] = &[
    ("Characteristic", "Характеристики"),
    ("Characteristics", "Характеристики"),
    ("Code", "Код"),
    ("Comment", "Комментарий"),
    ("DeletionMark", "ПометкаУдаления"),
    ("IsFolder", "ЭтоГруппа"),
    ("Link", "СвязиПараметровВыбора"),
    ("LinkItem", "LinkItem"),
    ("Name", "Имя"),
    ("Owner", "Владелец"),
    ("Parent", "Родитель"),
    ("PredefinedDataName", "ИмяПредопределенныхДанных"),
    ("Ref", "Ссылка"),
    ("StandardAttributes", "Стандартные реквизиты"),
    ("ChoiceFoldersAndItems", "Выбор групп и элементов"),
    ("ChoiceHistoryOnInput", "История выбора при вводе"),
    ("ChoiceParameters", "Параметры выбора"),
    ("CreateOnInput", "Создание при вводе"),
    ("DataHistory", "История данных"),
    ("EditFormat", "Формат редактирования"),
    ("ExtendedEdit", "Расширенное редактирование"),
    ("FillChecking", "Проверка заполнения"),
    ("FillFromFillingValue", "Заполнять из данных заполнения"),
    ("FillValue", "Значение заполнения"),
    ("Format", "Формат"),
    ("FullTextSearch", "Полнотекстовый поиск"),
    ("Indexing", "Индексировать"),
    ("MarkNegatives", "Выделять отрицательные"),
    ("Mask", "Маска"),
    ("MaxValue", "Максимальное значение"),
    ("MinValue", "Минимальное значение"),
    ("MultiLine", "Многострочный режим"),
    ("PasswordMode", "Режим пароля"),
    ("QuickChoice", "Быстрый выбор"),
    ("ToolTip", "Подсказка"),
    ("IncludeHelpInContents", "Включать в содержание справки"),
    ("Lead", "Ведущее"),
    ("Type", "Тип"),
    ("UsePurposes", "Назначения использования"),
    ("StandardAttributes.Account.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Account.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Account.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Account.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Account.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Account.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Account.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Account.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Account.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Account.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Account.Format", "Формат"),
    ("StandardAttributes.Account.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Account.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Account.Mask", "Маска"),
    ("StandardAttributes.Account.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Account.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Account.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Account.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Account.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Account.ToolTip", "Подсказка"),
    ("StandardAttributes.Account.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.ActionPeriod.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.ActionPeriod.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.ActionPeriod.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.ActionPeriod.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.ActionPeriod.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.ActionPeriod.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.ActionPeriod.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.ActionPeriod.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.ActionPeriod.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.ActionPeriod.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.ActionPeriod.Format", "Формат"),
    ("StandardAttributes.ActionPeriod.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.ActionPeriod.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.ActionPeriod.Mask", "Маска"),
    ("StandardAttributes.ActionPeriod.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.ActionPeriod.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.ActionPeriod.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.ActionPeriod.PasswordMode", "РежимПароля"),
    ("StandardAttributes.ActionPeriod.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.ActionPeriod.ToolTip", "Подсказка"),
    ("StandardAttributes.ActionPeriod.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Active.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Active.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Active.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Active.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Active.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Active.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Active.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Active.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Active.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Active.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Active.Format", "Формат"),
    ("StandardAttributes.Active.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Active.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Active.Mask", "Маска"),
    ("StandardAttributes.Active.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Active.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Active.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Active.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Active.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Active.ToolTip", "Подсказка"),
    ("StandardAttributes.Active.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.BegOfActionPeriod.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.BegOfActionPeriod.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.BegOfActionPeriod.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.BegOfActionPeriod.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.BegOfActionPeriod.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.BegOfActionPeriod.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.BegOfActionPeriod.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.BegOfActionPeriod.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.BegOfActionPeriod.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.BegOfActionPeriod.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.BegOfActionPeriod.Format", "Формат"),
    ("StandardAttributes.BegOfActionPeriod.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.BegOfActionPeriod.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.BegOfActionPeriod.Mask", "Маска"),
    ("StandardAttributes.BegOfActionPeriod.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.BegOfActionPeriod.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.BegOfActionPeriod.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.BegOfActionPeriod.PasswordMode", "РежимПароля"),
    ("StandardAttributes.BegOfActionPeriod.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.BegOfActionPeriod.ToolTip", "Подсказка"),
    ("StandardAttributes.BegOfActionPeriod.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.BegOfBasePeriod.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.BegOfBasePeriod.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.BegOfBasePeriod.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.BegOfBasePeriod.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.BegOfBasePeriod.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.BegOfBasePeriod.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.BegOfBasePeriod.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.BegOfBasePeriod.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.BegOfBasePeriod.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.BegOfBasePeriod.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.BegOfBasePeriod.Format", "Формат"),
    ("StandardAttributes.BegOfBasePeriod.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.BegOfBasePeriod.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.BegOfBasePeriod.Mask", "Маска"),
    ("StandardAttributes.BegOfBasePeriod.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.BegOfBasePeriod.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.BegOfBasePeriod.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.BegOfBasePeriod.PasswordMode", "РежимПароля"),
    ("StandardAttributes.BegOfBasePeriod.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.BegOfBasePeriod.ToolTip", "Подсказка"),
    ("StandardAttributes.BegOfBasePeriod.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.CalculationType.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.CalculationType.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.CalculationType.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.CalculationType.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.CalculationType.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.CalculationType.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.CalculationType.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.CalculationType.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.CalculationType.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.CalculationType.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.CalculationType.Format", "Формат"),
    ("StandardAttributes.CalculationType.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.CalculationType.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.CalculationType.Mask", "Маска"),
    ("StandardAttributes.CalculationType.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.CalculationType.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.CalculationType.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.CalculationType.PasswordMode", "РежимПароля"),
    ("StandardAttributes.CalculationType.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.CalculationType.ToolTip", "Подсказка"),
    ("StandardAttributes.CalculationType.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Code.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Code.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Code.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.Code.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Code.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Code.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Code.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Code.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Code.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Code.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Code.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Code.Format", "Формат"),
    ("StandardAttributes.Code.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Code.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.Code.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Code.Mask", "Маска"),
    ("StandardAttributes.Code.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Code.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Code.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Code.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Code.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Code.ToolTip", "Подсказка"),
    ("StandardAttributes.Code.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Completed.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Completed.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Completed.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.Completed.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Completed.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Completed.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Completed.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Completed.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Completed.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Completed.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Completed.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Completed.Format", "Формат"),
    ("StandardAttributes.Completed.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Completed.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.Completed.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Completed.Mask", "Маска"),
    ("StandardAttributes.Completed.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Completed.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Completed.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Completed.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Completed.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Completed.ToolTip", "Подсказка"),
    ("StandardAttributes.Completed.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Date.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Date.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Date.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.Date.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Date.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Date.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Date.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Date.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Date.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Date.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Date.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Date.Format", "Формат"),
    ("StandardAttributes.Date.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Date.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.Date.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Date.Mask", "Маска"),
    ("StandardAttributes.Date.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Date.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Date.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Date.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Date.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Date.ToolTip", "Подсказка"),
    ("StandardAttributes.Date.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.DeletionMark.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.DeletionMark.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.DeletionMark.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.DeletionMark.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.DeletionMark.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.DeletionMark.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.DeletionMark.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.DeletionMark.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.DeletionMark.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.DeletionMark.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.DeletionMark.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.DeletionMark.Format", "Формат"),
    ("StandardAttributes.DeletionMark.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.DeletionMark.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.DeletionMark.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.DeletionMark.Mask", "Маска"),
    ("StandardAttributes.DeletionMark.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.DeletionMark.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.DeletionMark.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.DeletionMark.PasswordMode", "РежимПароля"),
    ("StandardAttributes.DeletionMark.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.DeletionMark.ToolTip", "Подсказка"),
    ("StandardAttributes.DeletionMark.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Description.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Description.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Description.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.Description.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Description.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Description.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Description.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Description.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Description.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Description.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Description.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Description.Format", "Формат"),
    ("StandardAttributes.Description.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Description.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.Description.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Description.Mask", "Маска"),
    ("StandardAttributes.Description.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Description.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Description.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Description.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Description.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Description.ToolTip", "Подсказка"),
    ("StandardAttributes.Description.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.EndOfActionPeriod.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.EndOfActionPeriod.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.EndOfActionPeriod.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.EndOfActionPeriod.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.EndOfActionPeriod.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.EndOfActionPeriod.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.EndOfActionPeriod.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.EndOfActionPeriod.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.EndOfActionPeriod.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.EndOfActionPeriod.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.EndOfActionPeriod.Format", "Формат"),
    ("StandardAttributes.EndOfActionPeriod.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.EndOfActionPeriod.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.EndOfActionPeriod.Mask", "Маска"),
    ("StandardAttributes.EndOfActionPeriod.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.EndOfActionPeriod.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.EndOfActionPeriod.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.EndOfActionPeriod.PasswordMode", "РежимПароля"),
    ("StandardAttributes.EndOfActionPeriod.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.EndOfActionPeriod.ToolTip", "Подсказка"),
    ("StandardAttributes.EndOfActionPeriod.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.EndOfBasePeriod.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.EndOfBasePeriod.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.EndOfBasePeriod.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.EndOfBasePeriod.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.EndOfBasePeriod.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.EndOfBasePeriod.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.EndOfBasePeriod.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.EndOfBasePeriod.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.EndOfBasePeriod.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.EndOfBasePeriod.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.EndOfBasePeriod.Format", "Формат"),
    ("StandardAttributes.EndOfBasePeriod.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.EndOfBasePeriod.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.EndOfBasePeriod.Mask", "Маска"),
    ("StandardAttributes.EndOfBasePeriod.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.EndOfBasePeriod.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.EndOfBasePeriod.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.EndOfBasePeriod.PasswordMode", "РежимПароля"),
    ("StandardAttributes.EndOfBasePeriod.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.EndOfBasePeriod.ToolTip", "Подсказка"),
    ("StandardAttributes.EndOfBasePeriod.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.HeadTask.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.HeadTask.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.HeadTask.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.HeadTask.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.HeadTask.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.HeadTask.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.HeadTask.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.HeadTask.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.HeadTask.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.HeadTask.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.HeadTask.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.HeadTask.Format", "Формат"),
    ("StandardAttributes.HeadTask.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.HeadTask.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.HeadTask.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.HeadTask.Mask", "Маска"),
    ("StandardAttributes.HeadTask.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.HeadTask.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.HeadTask.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.HeadTask.PasswordMode", "РежимПароля"),
    ("StandardAttributes.HeadTask.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.HeadTask.ToolTip", "Подсказка"),
    ("StandardAttributes.HeadTask.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.IsFolder.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.IsFolder.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.IsFolder.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.IsFolder.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.IsFolder.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.IsFolder.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.IsFolder.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.IsFolder.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.IsFolder.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.IsFolder.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.IsFolder.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.IsFolder.Format", "Формат"),
    ("StandardAttributes.IsFolder.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.IsFolder.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.IsFolder.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.IsFolder.Mask", "Маска"),
    ("StandardAttributes.IsFolder.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.IsFolder.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.IsFolder.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.IsFolder.PasswordMode", "РежимПароля"),
    ("StandardAttributes.IsFolder.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.IsFolder.ToolTip", "Подсказка"),
    ("StandardAttributes.IsFolder.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.LineNumber.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.LineNumber.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.LineNumber.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.LineNumber.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.LineNumber.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.LineNumber.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.LineNumber.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.LineNumber.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.LineNumber.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.LineNumber.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.LineNumber.Format", "Формат"),
    ("StandardAttributes.LineNumber.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.LineNumber.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.LineNumber.Mask", "Маска"),
    ("StandardAttributes.LineNumber.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.LineNumber.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.LineNumber.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.LineNumber.PasswordMode", "РежимПароля"),
    ("StandardAttributes.LineNumber.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.LineNumber.ToolTip", "Подсказка"),
    ("StandardAttributes.LineNumber.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Number.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Number.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Number.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.Number.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Number.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Number.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Number.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Number.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Number.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Number.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Number.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Number.Format", "Формат"),
    ("StandardAttributes.Number.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Number.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.Number.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Number.Mask", "Маска"),
    ("StandardAttributes.Number.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Number.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Number.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Number.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Number.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Number.ToolTip", "Подсказка"),
    ("StandardAttributes.Number.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Owner.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Owner.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Owner.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.Owner.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Owner.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Owner.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Owner.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Owner.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Owner.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Owner.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Owner.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Owner.Format", "Формат"),
    ("StandardAttributes.Owner.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Owner.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.Owner.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Owner.Mask", "Маска"),
    ("StandardAttributes.Owner.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Owner.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Owner.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Owner.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Owner.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Owner.ToolTip", "Подсказка"),
    ("StandardAttributes.Owner.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Parent.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Parent.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Parent.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.Parent.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Parent.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Parent.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Parent.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Parent.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Parent.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Parent.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Parent.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Parent.Format", "Формат"),
    ("StandardAttributes.Parent.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Parent.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.Parent.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Parent.Mask", "Маска"),
    ("StandardAttributes.Parent.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Parent.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Parent.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Parent.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Parent.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Parent.ToolTip", "Подсказка"),
    ("StandardAttributes.Parent.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Period.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Period.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Period.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Period.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Period.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Period.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Period.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Period.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Period.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Period.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Period.Format", "Формат"),
    ("StandardAttributes.Period.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Period.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Period.Mask", "Маска"),
    ("StandardAttributes.Period.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Period.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Period.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Period.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Period.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Period.ToolTip", "Подсказка"),
    ("StandardAttributes.Period.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Predefined.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Predefined.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Predefined.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.Predefined.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Predefined.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Predefined.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Predefined.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Predefined.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Predefined.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Predefined.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Predefined.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Predefined.Format", "Формат"),
    ("StandardAttributes.Predefined.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Predefined.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.Predefined.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Predefined.Mask", "Маска"),
    ("StandardAttributes.Predefined.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Predefined.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Predefined.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Predefined.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Predefined.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Predefined.ToolTip", "Подсказка"),
    ("StandardAttributes.Predefined.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.PredefinedDataName.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.PredefinedDataName.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.PredefinedDataName.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.PredefinedDataName.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.PredefinedDataName.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.PredefinedDataName.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.PredefinedDataName.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.PredefinedDataName.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.PredefinedDataName.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.PredefinedDataName.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.PredefinedDataName.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.PredefinedDataName.Format", "Формат"),
    ("StandardAttributes.PredefinedDataName.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.PredefinedDataName.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.PredefinedDataName.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.PredefinedDataName.Mask", "Маска"),
    ("StandardAttributes.PredefinedDataName.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.PredefinedDataName.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.PredefinedDataName.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.PredefinedDataName.PasswordMode", "РежимПароля"),
    ("StandardAttributes.PredefinedDataName.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.PredefinedDataName.ToolTip", "Подсказка"),
    ("StandardAttributes.PredefinedDataName.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.RecordType.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.RecordType.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.RecordType.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.RecordType.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.RecordType.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.RecordType.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.RecordType.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.RecordType.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.RecordType.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.RecordType.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.RecordType.Format", "Формат"),
    ("StandardAttributes.RecordType.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.RecordType.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.RecordType.Mask", "Маска"),
    ("StandardAttributes.RecordType.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.RecordType.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.RecordType.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.RecordType.PasswordMode", "РежимПароля"),
    ("StandardAttributes.RecordType.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.RecordType.ToolTip", "Подсказка"),
    ("StandardAttributes.RecordType.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Recorder.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Recorder.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Recorder.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Recorder.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Recorder.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Recorder.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Recorder.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Recorder.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Recorder.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Recorder.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Recorder.Format", "Формат"),
    ("StandardAttributes.Recorder.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Recorder.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Recorder.Mask", "Маска"),
    ("StandardAttributes.Recorder.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Recorder.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Recorder.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Recorder.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Recorder.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Recorder.ToolTip", "Подсказка"),
    ("StandardAttributes.Recorder.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Ref.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Ref.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Ref.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.Ref.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Ref.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Ref.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Ref.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Ref.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Ref.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Ref.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Ref.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Ref.Format", "Формат"),
    ("StandardAttributes.Ref.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Ref.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.Ref.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Ref.Mask", "Маска"),
    ("StandardAttributes.Ref.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Ref.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Ref.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Ref.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Ref.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Ref.ToolTip", "Подсказка"),
    ("StandardAttributes.Ref.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.RegistrationPeriod.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.RegistrationPeriod.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.RegistrationPeriod.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.RegistrationPeriod.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.RegistrationPeriod.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.RegistrationPeriod.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.RegistrationPeriod.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.RegistrationPeriod.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.RegistrationPeriod.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.RegistrationPeriod.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.RegistrationPeriod.Format", "Формат"),
    ("StandardAttributes.RegistrationPeriod.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.RegistrationPeriod.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.RegistrationPeriod.Mask", "Маска"),
    ("StandardAttributes.RegistrationPeriod.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.RegistrationPeriod.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.RegistrationPeriod.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.RegistrationPeriod.PasswordMode", "РежимПароля"),
    ("StandardAttributes.RegistrationPeriod.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.RegistrationPeriod.ToolTip", "Подсказка"),
    ("StandardAttributes.RegistrationPeriod.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.ReversingEntry.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.ReversingEntry.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.ReversingEntry.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.ReversingEntry.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.ReversingEntry.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.ReversingEntry.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.ReversingEntry.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.ReversingEntry.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.ReversingEntry.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.ReversingEntry.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.ReversingEntry.Format", "Формат"),
    ("StandardAttributes.ReversingEntry.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.ReversingEntry.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.ReversingEntry.Mask", "Маска"),
    ("StandardAttributes.ReversingEntry.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.ReversingEntry.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.ReversingEntry.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.ReversingEntry.PasswordMode", "РежимПароля"),
    ("StandardAttributes.ReversingEntry.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.ReversingEntry.ToolTip", "Подсказка"),
    ("StandardAttributes.ReversingEntry.TypeReductionMode", "РежимСокращенияТипа"),
    ("StandardAttributes.Started.ChoiceForm", "ФормаВыбора"),
    ("StandardAttributes.Started.ChoiceHistoryOnInput", "ИсторияВыбораПриВводе"),
    ("StandardAttributes.Started.ChoiceParameterLinks", "СвязиПараметровВыбора"),
    ("StandardAttributes.Started.ChoiceParameters", "ПараметрыВыбора"),
    ("StandardAttributes.Started.CreateOnInput", "СозданиеПриВводе"),
    ("StandardAttributes.Started.DataHistory", "ИсторияДанных"),
    ("StandardAttributes.Started.EditFormat", "ФорматРедактирования"),
    ("StandardAttributes.Started.ExtendedEdit", "РасширенноеРедактирование"),
    ("StandardAttributes.Started.FillChecking", "ПроверкаЗаполнения"),
    ("StandardAttributes.Started.FillFromFillingValue", "ЗаполнятьИзДанныхЗаполнения"),
    ("StandardAttributes.Started.FillValue", "ЗначениеЗаполнения"),
    ("StandardAttributes.Started.Format", "Формат"),
    ("StandardAttributes.Started.FullTextSearch", "ПолнотекстовыйПоиск"),
    ("StandardAttributes.Started.LinkByType", "СвязьПоТипу"),
    ("StandardAttributes.Started.MarkNegatives", "ВыделятьОтрицательные"),
    ("StandardAttributes.Started.Mask", "Маска"),
    ("StandardAttributes.Started.MaxValue", "МаксимальноеЗначение"),
    ("StandardAttributes.Started.MinValue", "МинимальноеЗначение"),
    ("StandardAttributes.Started.MultiLine", "МногострочныйРежим"),
    ("StandardAttributes.Started.PasswordMode", "РежимПароля"),
    ("StandardAttributes.Started.QuickChoice", "БыстрыйВыбор"),
    ("StandardAttributes.Started.ToolTip", "Подсказка"),
    ("StandardAttributes.Started.TypeReductionMode", "РежимСокращенияТипа"),
    ("Synonym", "Синоним"),
    ("item", "item"),
    ("value", "value"),
];

/// Properties of an object's standard attributes. The platform prints them
/// with its object wording (spaces), not with the concatenated attribute
/// spelling (`Проверка заполнения`, not `ПроверкаЗаполнения`).
#[rustfmt::skip]
const STANDARD_ATTRIBUTE_PROPERTIES: &[(&str, &str)] = &[
    ("ChoiceFoldersAndItems", "Выбор групп и элементов"),
    ("ChoiceForm", "Форма выбора"),
    ("ChoiceHistoryOnInput", "История выбора при вводе"),
    ("ChoiceParameterLinks", "Связи параметров выбора"),
    ("ChoiceParameters", "Параметры выбора"),
    ("CreateOnInput", "Создание при вводе"),
    ("DataHistory", "История данных"),
    ("DefaultPresentation", "Основное представление"),
    ("DenyIncompleteValues", "Запрет незаполненных значений"),
    ("EditFormat", "Формат редактирования"),
    ("ExtendedEdit", "Расширенное редактирование"),
    ("ExtendedRecordPresentation", "Расширенное представление записи"),
    ("FillChecking", "Проверка заполнения"),
    ("FillFromFillingValue", "Заполнять из данных заполнения"),
    ("FillValue", "Значение заполнения"),
    ("Format", "Формат"),
    ("FullTextSearch", "Полнотекстовый поиск"),
    ("Group", "Группа"),
    ("IncludeHelpInContents", "Включать в содержание справки"),
    ("Indexing", "Индексировать"),
    ("Lead", "Ведущее"),
    ("LineNumberLength", "Длина номера строки"),
    ("LinkByType", "Связь по типу"),
    ("MainFilter", "Основной отбор"),
    ("MarkNegatives", "Выделять отрицательные"),
    ("Mask", "Маска"),
    ("Master", "Ведущее"),
    ("MaxValue", "Максимальное значение"),
    ("MinValue", "Минимальное значение"),
    ("MultiLine", "Многострочный режим"),
    ("PasswordMode", "Режим пароля"),
    ("ProhibitIncompleteValues", "Запрет незаполненных значений"),
    ("QuickChoice", "Быстрый выбор"),
    ("RecordPresentation", "Представление записи"),
    ("Shortcut", "Сочетание клавиш"),
    ("ToolTip", "Подсказка"),
    ("Type", "Тип"),
    ("TypeReductionMode", "Режим сокращения типа"),
    ("Use", "Использование"),
    ("UsePurposes", "Назначения использования"),
];

/// The English wording of the standard attribute properties, measured on the
/// platform's English `/CompareCfg` reports.
#[rustfmt::skip]
const STANDARD_ATTRIBUTE_PROPERTIES_EN: &[(&str, &str)] = &[
    ("ChoiceFoldersAndItems", "Group/item selection"),
    ("ChoiceForm", "Choice form"),
    ("ChoiceHistoryOnInput", "Show choice history"),
    ("ChoiceParameterLinks", "Filter by reference"),
    ("ChoiceParameters", "Filter by value"),
    ("CreateOnInput", "Create items from drop-down list"),
    ("DataHistory", "Track versions"),
    ("DefaultPresentation", "Default presentation"),
    ("DenyIncompleteValues", "No empty values"),
    ("EditFormat", "Editing format"),
    ("ExtendedEdit", "Advanced edit"),
    ("ExtendedRecordPresentation", "Extended record presentation"),
    ("FillChecking", "Required field"),
    ("FillFromFillingValue", "Autofill"),
    ("FillValue", "Default value"),
    ("Format", "Format"),
    ("FullTextSearch", "Full-text search"),
    ("Group", "Group"),
    ("IncludeHelpInContents", "Include in help contents"),
    ("Indexing", "Index"),
    ("Lead", "Master"),
    ("LineNumberLength", "Line number length"),
    ("LinkByType", "Link by type"),
    ("MainFilter", "Main filter"),
    ("MarkNegatives", "Highlight negative values"),
    ("Mask", "Mask"),
    ("Master", "Master"),
    ("MaxValue", "Maximum value"),
    ("MinValue", "Minimum value"),
    ("MultiLine", "Multiline mode"),
    ("PasswordMode", "Conceal value"),
    ("ProhibitIncompleteValues", "No empty values"),
    ("QuickChoice", "Show in drop-down list"),
    ("RecordPresentation", "Record presentation"),
    ("Shortcut", "Keyboard shortcut"),
    ("ToolTip", "Tooltip"),
    ("Type", "Type"),
    ("TypeReductionMode", "Type shrinking mode"),
    ("Use", "Use"),
    ("UsePurposes", "Use purposes"),
];

/// The labels a tag carries across every owner, when they all agree: a tag
/// missing from the kind's own table (`BasedOn`, `DataLockFields`) still has
/// one measured name.
static UNIQUE_TAGS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut seen = HashMap::<&str, (&str, bool)>::new();
    for (_, tag, label) in PROPERTIES {
        match seen.get(tag) {
            Some((other, _)) if other != label => {
                if let Some(entry) = seen.get_mut(tag) {
                    entry.1 = true;
                }
            }
            Some(_) => {}
            None => {
                seen.insert(tag, (label, false));
            }
        }
    }
    seen.into_iter()
        .filter(|(_, (_, conflicted))| !*conflicted)
        .map(|(tag, (label, _))| (tag, label))
        .collect()
});

impl Labels for Russian {
    fn kind<'a>(&self, tag: &'a str) -> &'a str {
        match tag {
            "Configuration" => "Конфигурация",
            "Language" => "Язык",
            "Subsystem" => "Подсистема",
            "StyleItem" => "ЭлементСтиля",
            "Style" => "Стиль",
            "Interface" => "Интерфейс",
            "CommonPicture" => "ОбщаяКартинка",
            "SessionParameter" => "ПараметрСеанса",
            "Role" => "Роль",
            "CommonTemplate" => "ОбщийМакет",
            "FilterCriterion" => "КритерийОтбора",
            "CommonModule" => "ОбщийМодуль",
            "CommonAttribute" => "ОбщийРеквизит",
            "ExchangePlan" => "ПланОбмена",
            "XDTOPackage" => "ПакетXDTO",
            "WebService" => "WebСервис",
            "HTTPService" => "HTTPСервис",
            "WSReference" => "WSСсылка",
            "WebSocketClient" => "WebSocketКлиент",
            "EventSubscription" => "ПодпискаНаСобытие",
            "ScheduledJob" => "РегламентноеЗадание",
            "SettingsStorage" => "ХранилищеНастроек",
            "FunctionalOption" => "ФункциональнаяОпция",
            "FunctionalOptionsParameter" => "ПараметрФункциональныхОпций",
            "DefinedType" => "ОпределяемыйТип",
            "Bot" => "Бот",
            "CommonCommand" => "ОбщаяКоманда",
            "CommandGroup" => "ГруппаКоманд",
            "Constant" => "Константа",
            "CommonForm" => "ОбщаяФорма",
            "Catalog" => "Справочник",
            "Document" => "Документ",
            "DocumentNumerator" => "НумераторДокументов",
            "Sequence" => "Последовательность",
            "DocumentJournal" => "ЖурналДокументов",
            "Enum" => "Перечисление",
            "Report" => "Отчет",
            "DataProcessor" => "Обработка",
            "InformationRegister" => "РегистрСведений",
            "AccumulationRegister" => "РегистрНакопления",
            "ChartOfCharacteristicTypes" => "ПланВидовХарактеристик",
            "ChartOfAccounts" => "ПланСчетов",
            "AccountingRegister" => "РегистрБухгалтерии",
            "ChartOfCalculationTypes" => "ПланВидовРасчета",
            "CalculationRegister" => "РегистрРасчета",
            "BusinessProcess" => "БизнесПроцесс",
            "Task" => "Задача",
            "ExternalDataSource" => "ВнешнийИсточникДанных",
            "ExternalDataSourceTable" => "Таблица",
            "ExternalDataSourceCube" => "Куб",
            "ExternalDataSourceCubeDimensionTable" => "ТаблицаИзмерения",
            "ExternalDataSourceFunction" => "Функция",
            "Table" => "Таблица",
            "Cube" => "Куб",
            "DimensionTable" => "ТаблицаИзмерения",
            "Function" => "Функция",
            "Field" => "Поле",
            "EnumValue" => "ЗначениеПеречисления",
            "AccountingFlag" => "ПризнакУчета",
            "ExtDimensionAccountingFlag" => "ПризнакУчетаСубконто",
            "AddressingAttribute" => "РеквизитАдресации",
            "IntegrationService" => "СервисИнтеграции",
            "Attribute" => "Реквизит",
            "TabularSection" => "ТабличнаяЧасть",
            "Operation" => "Операция",
            "Parameter" => "Параметр",
            "URLTemplate" => "ШаблонURL",
            "Method" => "Метод",
            "IntegrationServiceChannel" => "КаналСервисаИнтеграции",
            "Form" => "Форма",
            "Template" => "Макет",
            "Command" => "Команда",
            "Dimension" => "Измерение",
            "Resource" => "Ресурс",
            "Recalculation" => "Перерасчет",
            "Column" => "Графа",
            other => other,
        }
    }

    fn property<'a>(&self, owner: &str, tag: &'a str) -> &'a str {
        let owner = if owner.starts_with("StandardAttribute") {
            "Attribute"
        } else if matches!(
            owner,
            "Attribute"
                | "TabularAttribute"
                | "TabularSection"
                | "AccountingFlag"
                | "ExtDimensionAccountingFlag"
        ) {
            if let Some(label) = STANDARD_ATTRIBUTE_PROPERTIES
                .iter()
                .find_map(|(name, label)| (*name == tag).then_some(*label))
            {
                return label;
            }
            "Attribute"
        } else {
            owner
        };
        PROPERTIES
            .iter()
            .find_map(|(class, name, label)| (*class == owner && *name == tag).then_some(*label))
            .or_else(|| {
                NAMES
                    .iter()
                    .find_map(|(name, label)| (*name == tag).then_some(*label))
            })
            .or_else(|| UNIQUE_TAGS.get(tag).copied())
            .unwrap_or(tag)
    }

    fn property_of<'a>(&self, class: NodeClass, owner: &str, tag: &'a str) -> &'a str {
        // A standard attribute's own properties keep the concatenated
        // identifiers (`СвязиПараметровВыбора`, `БыстрыйВыбор`): the owner
        // already names its kind, and the attribute table holds them.
        if class.is_standard() {
            return self.property(owner, tag);
        }
        // A chart of accounts' `ExtDimensionTypes` property heads a reference
        // list whose label is written in words (`Виды субконто`), while the
        // standard tabular section of the same tag keeps the one-word name
        // (`ВидыСубконто`) through the table above.
        if class == NodeClass::Object && owner == "ChartOfAccounts" && tag == "ExtDimensionTypes" {
            return "Виды субконто";
        }
        // The same for a chart of calculation types: the property is
        // `Базовые планы видов расчета`, the standard tabular section of the
        // same tag keeps `БазовыеВидыРасчета`.
        if class == NodeClass::Object
            && owner == "ChartOfCalculationTypes"
            && tag == "BaseCalculationTypes"
        {
            return "Базовые планы видов расчета";
        }
        // A register's addressing attribute is an ordinary attribute for the
        // platform, even though its XML tag is its own.
        if class == NodeClass::AddressingAttribute {
            return self.property("Attribute", tag);
        }
        let class = class.family();
        if class != NodeClass::Object && class != NodeClass::Attribute {
            // A class with its own vocabulary names its properties itself
            // (`Table`, `Cube`, `Dimension`); the object-level names are the
            // fallback for the tags the class does not have.
            if let Some(label) = PROPERTIES.iter().find_map(|(name, tag_name, label)| {
                (*name == class.key() && *tag_name == tag).then_some(*label)
            }) {
                return label;
            }
        }
        self.property(owner, tag)
    }
}

#[cfg(test)]
mod tests {
    use super::{English, Labels, NodeClass, Russian};

    #[test]
    fn a_command_tooltip_has_its_russian_label() {
        assert_eq!(Russian.property("Command", "ToolTip"), "Подсказка");
    }

    #[test]
    fn a_command_tooltip_is_english_in_the_english_report() {
        assert_eq!(English.property("Command", "ToolTip"), "Tooltip");
    }

    #[test]
    fn a_standard_attribute_keeps_its_concatenated_name_in_both_reports() {
        let owner = "StandardAttribute:Catalog";
        assert_eq!(
            Russian.property_of(NodeClass::StandardAttribute, owner, "DataHistory"),
            "ИсторияДанных"
        );
        assert_eq!(
            English.property_of(NodeClass::StandardAttribute, owner, "DataHistory"),
            "ИсторияДанных"
        );
    }

    #[test]
    fn an_ordinary_attribute_keeps_the_spaced_name() {
        assert_eq!(
            Russian.property_of(NodeClass::Attribute, "Catalog", "DataHistory"),
            "История данных"
        );
        assert_eq!(
            English.property_of(NodeClass::Attribute, "Catalog", "DataHistory"),
            "Track versions"
        );
    }

    #[test]
    fn an_addressing_attribute_borrows_the_attribute_vocabulary() {
        assert_eq!(
            Russian.property_of(
                NodeClass::AddressingAttribute,
                "Task",
                "ChoiceParameterLinks"
            ),
            "Связи параметров выбора"
        );
        assert_eq!(
            English.property_of(
                NodeClass::AddressingAttribute,
                "Task",
                "ChoiceParameterLinks"
            ),
            "Filter by reference"
        );
    }

    #[test]
    fn a_class_vocabulary_names_its_own_properties() {
        assert_eq!(
            English.property_of(NodeClass::Dimension, "AccumulationRegister", "Format"),
            "Format"
        );
        assert_eq!(
            English.property_of(NodeClass::Field, "ExternalDataSource", "FillValue"),
            "Default value"
        );
        assert_eq!(
            English.property_of(NodeClass::Table, "ExternalDataSource", "TableType"),
            "Table type"
        );
    }

    #[test]
    fn an_object_property_falls_back_to_the_object_vocabulary() {
        assert_eq!(
            English.property_of(NodeClass::Object, "WebSocketClient", "Predefined"),
            "Predefined"
        );
        assert_eq!(
            Russian.property_of(NodeClass::Object, "WebSocketClient", "Predefined"),
            "Предопределенный"
        );
    }

    #[test]
    fn the_object_kind_resolves_a_shared_russian_name() {
        assert_eq!(
            English.property_of(NodeClass::Object, "CalculationRegister", "Periodicity"),
            "Period"
        );
        assert_eq!(
            English.property_of(NodeClass::Object, "InformationRegister", "Periodicity"),
            "Periodicity"
        );
    }
}
