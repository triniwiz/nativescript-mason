param([string] $Filename, [AllowEmptyString()][string] $FeatureList)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Reflection.Metadata
$Features = $FeatureList -split ','
$Stream = [System.IO.File]::OpenRead($Filename)
$Reader = [System.Reflection.PortableExecutable.PEReader]::new($Stream)
try {
  $Metadata = [System.Reflection.Metadata.PEReaderExtensions]::GetMetadataReader($Reader)
  $Classes = @{}
  foreach ($Handle in $Metadata.TypeDefinitions) {
    $Type = $Metadata.GetTypeDefinition($Handle)
    if ($Metadata.GetString($Type.Namespace) -eq 'NativeScript.Mason') {
      $Classes[$Metadata.GetString($Type.Name)] = $true
    }
  }
  foreach ($Name in @('Mason', 'Node', 'View', 'Style', 'Css')) {
    if (-not $Classes.ContainsKey($Name)) { throw "WinRT metadata is missing $Name" }
  }
  $Widgets = @{
    'inputs' = @('Input', 'TextArea')
    'rich-text' = @('Text', 'TextNode', 'Br', 'TextAutomationPeer', 'InlineAutomationPeer')
    'images' = @('Image')
    'buttons' = @('Button')
    'lists' = @('Li', 'List')
    'web-elements' = @('SummaryAutomationPeer')
  }
  foreach ($Feature in $Widgets.Keys) {
    foreach ($Name in $Widgets[$Feature]) {
      if ($Classes.ContainsKey($Name) -ne ($Feature -in $Features)) {
        throw "WinRT metadata class $Name does not match feature $Feature"
      }
    }
  }
  Write-Host "Verified WinRT metadata for $FeatureList"
}
finally {
  $Reader.Dispose()
  $Stream.Dispose()
}
