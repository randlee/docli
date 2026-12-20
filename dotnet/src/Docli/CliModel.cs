using System.Diagnostics.CodeAnalysis;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Docli;

public sealed class CliModel
{
    public CliModel()
    {
    }

    // Source generation sets every init-only property from constructor arguments and
    // passes null for omitted JSON members, which would erase the property initializers.
    [JsonConstructor]
    [SetsRequiredMembers]
    internal CliModel(
        string name,
        string? version = null,
        string? description = null,
        string? longDescription = null,
        string? epilogue = null,
        string? usage = null,
        List<OptionSpec>? options = null,
        List<ArgumentSpec>? arguments = null,
        List<CliModel>? subcommands = null,
        Sections? sections = null,
        List<SeeAlso>? seeAlso = null,
        List<ErrorCodeSpec>? errorCatalog = null)
    {
        if (name is null)
        {
            throw new JsonException("Missing required property 'name'.");
        }

        Name = name;
        Version = version;
        Description = description ?? "";
        LongDescription = longDescription ?? "";
        Epilogue = epilogue ?? "";
        Usage = usage ?? "";
        Options = options ?? [];
        Arguments = arguments ?? [];
        Subcommands = subcommands ?? [];
        Sections = sections ?? new Sections();
        SeeAlso = seeAlso ?? [];
        ErrorCatalog = errorCatalog ?? [];
    }

    [JsonPropertyName("name")]
    public required string Name { get; init; }

    [JsonPropertyName("version")]
    public string? Version { get; init; }

    [JsonPropertyName("description")]
    public string Description { get; init; } = "";

    [JsonPropertyName("long_description")]
    public string LongDescription { get; init; } = "";

    [JsonPropertyName("epilogue")]
    public string Epilogue { get; init; } = "";

    [JsonPropertyName("usage")]
    public string Usage { get; init; } = "";

    [JsonPropertyName("options")]
    public List<OptionSpec> Options { get; init; } = [];

    [JsonPropertyName("arguments")]
    public List<ArgumentSpec> Arguments { get; init; } = [];

    [JsonPropertyName("subcommands")]
    public List<CliModel> Subcommands { get; init; } = [];

    [JsonPropertyName("sections")]
    public Sections Sections { get; init; } = new();

    [JsonPropertyName("see_also")]
    public List<SeeAlso> SeeAlso { get; init; } = [];

    [JsonPropertyName("error_catalog")]
    public List<ErrorCodeSpec> ErrorCatalog { get; init; } = [];

    [JsonExtensionData]
    public Dictionary<string, JsonElement> Extra { get; set; } = new();
}

public sealed class SeeAlso
{
    public SeeAlso() { }

    [JsonConstructor]
    internal SeeAlso(string? cli = null, List<string>? command = null, string? href = null, string? label = null)
    {
        Cli = cli;
        Command = command ?? [];
        Href = href;
        Label = label;
    }

    [JsonPropertyName("cli")]
    public string? Cli { get; init; }

    [JsonPropertyName("command")]
    public List<string> Command { get; init; } = [];

    [JsonPropertyName("href")]
    public string? Href { get; init; }

    [JsonPropertyName("label")]
    public string? Label { get; init; }

    [JsonExtensionData]
    public Dictionary<string, JsonElement> Extra { get; set; } = new();
}

public sealed class Sections
{
    public Sections()
    {
    }

    [JsonConstructor]
    internal Sections(
        List<EnvVar>? environment = null,
        List<ExitCode>? exitCodes = null,
        List<ErrorCodeSpec>? errorCodes = null)
    {
        Environment = environment ?? [];
        ExitCodes = exitCodes ?? [];
        ErrorCodes = errorCodes ?? [];
    }

    [JsonPropertyName("environment")]
    public List<EnvVar> Environment { get; init; } = [];

    [JsonPropertyName("exit_codes")]
    public List<ExitCode> ExitCodes { get; init; } = [];

    [JsonPropertyName("error_codes")]
    public List<ErrorCodeSpec> ErrorCodes { get; init; } = [];

    [JsonExtensionData]
    public Dictionary<string, JsonElement> Extra { get; set; } = new();
}

public sealed class EnvVar
{
    public EnvVar()
    {
    }

    [JsonConstructor]
    [SetsRequiredMembers]
    internal EnvVar(string name, string? description = null, string? option = null)
    {
        if (name is null)
        {
            throw new JsonException("Missing required property 'name'.");
        }

        Name = name;
        Description = description ?? "";
        Option = option;
    }

    [JsonPropertyName("name")]
    public required string Name { get; init; }

    [JsonPropertyName("description")]
    public string Description { get; init; } = "";

    [JsonPropertyName("option")]
    public string? Option { get; init; }

    [JsonExtensionData]
    public Dictionary<string, JsonElement> Extra { get; set; } = new();
}

public sealed class ExitCode
{
    public ExitCode()
    {
    }

    [JsonConstructor]
    [SetsRequiredMembers]
    internal ExitCode(int? code, string meaning)
    {
        if (code is null)
        {
            throw new JsonException("Missing required property 'code'.");
        }

        if (meaning is null)
        {
            throw new JsonException("Missing required property 'meaning'.");
        }

        Code = code;
        Meaning = meaning;
    }

    [JsonPropertyName("code")]
    public required int? Code { get; init; }

    [JsonPropertyName("meaning")]
    public required string Meaning { get; init; }

    [JsonExtensionData]
    public Dictionary<string, JsonElement> Extra { get; set; } = new();
}

public sealed class ErrorCodeSpec
{
    public ErrorCodeSpec()
    {
    }

    [JsonConstructor]
    [SetsRequiredMembers]
    internal ErrorCodeSpec(string code, string meaning, int? exitCode = null)
    {
        if (code is null)
        {
            throw new JsonException("Missing required property 'code'.");
        }

        if (meaning is null)
        {
            throw new JsonException("Missing required property 'meaning'.");
        }

        Code = code;
        Meaning = meaning;
        ExitCode = exitCode;
    }

    [JsonPropertyName("code")]
    public required string Code { get; init; }

    [JsonPropertyName("meaning")]
    public required string Meaning { get; init; }

    [JsonPropertyName("exit_code")]
    public int? ExitCode { get; init; }

    [JsonPropertyName("crate")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Crate { get; init; }

    [JsonPropertyName("module")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Module { get; init; }

    [JsonPropertyName("class")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Class { get; init; }

    [JsonPropertyName("class_description")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? ClassDescription { get; init; }

    [JsonPropertyName("class_metadata")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public JsonElement? ClassMetadata { get; init; }

    [JsonPropertyName("severity")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Severity { get; init; }

    [JsonPropertyName("hint")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Hint { get; init; }

    [JsonPropertyName("description")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Description { get; init; }

    [JsonPropertyName("since")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Since { get; init; }

    [JsonPropertyName("deprecated")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Deprecated { get; init; }

    [JsonPropertyName("python_exception")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? PythonException { get; init; }

    [JsonPropertyName("exit_code_varies_by_command")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public bool? ExitCodeVariesByCommand { get; init; }

    [JsonPropertyName("placeholders")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public List<ErrorCodePlaceholder>? Placeholders { get; init; }

    [JsonPropertyName("alternative_messages")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public List<string>? AlternativeMessages { get; init; }

    [JsonPropertyName("alternative_rows")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public List<JsonElement>? AlternativeRows { get; init; }

    [JsonPropertyName("overlay_metadata")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public Dictionary<string, JsonElement>? OverlayMetadata { get; init; }

    [JsonPropertyName("catalog_metadata")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public JsonElement? CatalogMetadata { get; init; }

    [JsonPropertyName("shares_wire")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public bool? SharesWire { get; init; }

    [JsonExtensionData]
    public Dictionary<string, JsonElement> Extra { get; set; } = new();
}

public sealed class ErrorCodePlaceholder
{
    public ErrorCodePlaceholder() { }

    [JsonPropertyName("name")]
    public string Name { get; init; } = "";

    [JsonPropertyName("type")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Type { get; init; }

    [JsonPropertyName("description")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Description { get; init; }

    [JsonExtensionData]
    public Dictionary<string, JsonElement> Extra { get; set; } = new();
}

public sealed class OptionSpec
{
    public OptionSpec()
    {
    }

    [JsonConstructor]
    [SetsRequiredMembers]
    internal OptionSpec(
        string name,
        string? @long = null,
        string? @short = null,
        string? help = null,
        string? longHelp = null,
        string? valueName = null,
        bool required = false,
        string? defaultValue = null,
        List<string>? choices = null,
        int? minValues = null,
        int? maxValues = null)
    {
        if (name is null)
        {
            throw new JsonException("Missing required property 'name'.");
        }

        Name = name;
        Long = @long;
        Short = @short;
        Help = help ?? "";
        LongHelp = longHelp ?? "";
        ValueName = valueName;
        Required = required;
        DefaultValue = defaultValue;
        Choices = choices ?? [];
        MinValues = minValues;
        MaxValues = maxValues;
    }

    [JsonPropertyName("name")]
    public required string Name { get; init; }

    [JsonPropertyName("long")]
    public string? Long { get; init; }

    [JsonPropertyName("short")]
    public string? Short { get; init; }

    [JsonPropertyName("help")]
    public string Help { get; init; } = "";

    [JsonPropertyName("long_help")]
    public string LongHelp { get; init; } = "";

    [JsonPropertyName("value_name")]
    public string? ValueName { get; init; }

    [JsonPropertyName("required")]
    public bool Required { get; init; }

    [JsonPropertyName("default_value")]
    public string? DefaultValue { get; init; }

    [JsonPropertyName("choices")]
    public List<string> Choices { get; init; } = [];

    [JsonPropertyName("min_values")]
    public int? MinValues { get; init; }

    [JsonPropertyName("max_values")]
    public int? MaxValues { get; init; }

    [JsonExtensionData]
    public Dictionary<string, JsonElement> Extra { get; set; } = new();
}

public sealed class ArgumentSpec
{
    public ArgumentSpec()
    {
    }

    [JsonConstructor]
    [SetsRequiredMembers]
    internal ArgumentSpec(
        string name,
        string? help = null,
        bool required = false,
        string? defaultValue = null,
        List<string>? choices = null)
    {
        if (name is null)
        {
            throw new JsonException("Missing required property 'name'.");
        }

        Name = name;
        Help = help ?? "";
        Required = required;
        DefaultValue = defaultValue;
        Choices = choices ?? [];
    }

    [JsonPropertyName("name")]
    public required string Name { get; init; }

    [JsonPropertyName("help")]
    public string Help { get; init; } = "";

    [JsonPropertyName("required")]
    public bool Required { get; init; }

    [JsonPropertyName("default_value")]
    public string? DefaultValue { get; init; }

    [JsonPropertyName("choices")]
    public List<string> Choices { get; init; } = [];

    [JsonExtensionData]
    public Dictionary<string, JsonElement> Extra { get; set; } = new();
}

[JsonSourceGenerationOptions(
    WriteIndented = true,
    DefaultIgnoreCondition = JsonIgnoreCondition.Never,
    PropertyNamingPolicy = JsonKnownNamingPolicy.Unspecified)]
[JsonSerializable(typeof(CliModel))]
public sealed partial class DocliJsonContext : JsonSerializerContext
{
}

public static class CliModelJson
{
    public static string Serialize(CliModel model)
    {
        return JsonSerializer.Serialize(model, DocliJsonContext.Default.CliModel);
    }

    public static CliModel Deserialize(string json)
    {
        using (var document = JsonDocument.Parse(json))
        {
            ValidateReservedShapes(document.RootElement);
        }
        var model = JsonSerializer.Deserialize(json, DocliJsonContext.Default.CliModel);
        if (model is null)
        {
            throw new JsonException("CliModel JSON was null.");
        }

        return model;
    }

    private static void ValidateReservedShapes(JsonElement command)
    {
        if (command.ValueKind != JsonValueKind.Object)
        {
            return;
        }

        if (command.TryGetProperty("sections", out var sections) && sections.ValueKind != JsonValueKind.Object)
        {
            throw new JsonException("sections must be an object.");
        }
        if (sections.ValueKind == JsonValueKind.Object)
        {
            foreach (var field in new[] { "environment", "exit_codes", "error_codes" })
            {
                if (sections.TryGetProperty(field, out var items) && items.ValueKind != JsonValueKind.Array)
                {
                    throw new JsonException($"sections.{field} must be an array.");
                }
            }
        }
        if (command.TryGetProperty("see_also", out var seeAlso) && seeAlso.ValueKind != JsonValueKind.Array)
        {
            throw new JsonException("see_also must be an array.");
        }
        if (seeAlso.ValueKind == JsonValueKind.Array)
        {
            var index = 0;
            foreach (var link in seeAlso.EnumerateArray())
            {
                if (link.ValueKind != JsonValueKind.Object)
                {
                    throw new JsonException($"see_also[{index}] must be an object.");
                }
                if (link.TryGetProperty("resolved_href", out _))
                {
                    throw new JsonException($"see_also[{index}].resolved_href is reserved.");
                }
                foreach (var field in new[] { "cli", "href", "label" })
                {
                    if (link.TryGetProperty(field, out var value) && value.ValueKind is not (JsonValueKind.Null or JsonValueKind.String))
                    {
                        throw new JsonException($"see_also[{index}].{field} must be a string or null.");
                    }
                }
                if (link.TryGetProperty("command", out var commandPath))
                {
                    if (commandPath.ValueKind != JsonValueKind.Array || commandPath.EnumerateArray().Any(part => part.ValueKind != JsonValueKind.String))
                    {
                        throw new JsonException($"see_also[{index}].command must be an array of strings.");
                    }
                }
                index++;
            }
        }
        if (command.TryGetProperty("subcommands", out var children) && children.ValueKind == JsonValueKind.Array)
        {
            foreach (var child in children.EnumerateArray())
            {
                ValidateReservedShapes(child);
            }
        }
    }
}
