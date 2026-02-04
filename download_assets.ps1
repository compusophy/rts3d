# CONQUEST 3D - Asset Downloader
# Downloads free CC0 assets from Kenney.nl and extracts GLB models

$ErrorActionPreference = "Stop"
$assetDir = "assets"

Write-Host "=== CONQUEST 3D Asset Downloader ===" -ForegroundColor Cyan
Write-Host "Downloading free CC0 assets from Kenney.nl..." -ForegroundColor Yellow

# Create directories
New-Item -ItemType Directory -Force -Path "$assetDir/models" | Out-Null

# Asset URLs (Kenney.nl - CC0 License)
$assets = @(
    @{
        Name = "mini-dungeon"
        Url = "https://kenney.nl/media/pages/assets/mini-dungeon/2de2de674e-1709221094/kenney_mini-dungeon.zip"
    },
    @{
        Name = "fantasy-town"
        Url = "https://kenney.nl/media/pages/assets/fantasy-town-kit/40ed2a2d51-1754222374/kenney_fantasy-town-kit_2.0.zip"
    },
    @{
        Name = "nature-kit"
        Url = "https://kenney.nl/media/pages/assets/nature-kit/8334871c74-1677698939/kenney_nature-kit.zip"
    },
    @{
        Name = "animated-chars"
        Url = "https://kenney.nl/media/pages/assets/animated-characters-1/8c3221c3de-1694862559/kenney_animated-characters-1.zip"
    }
)

foreach ($asset in $assets) {
    $zipPath = "$assetDir/$($asset.Name).zip"
    $extractPath = "$assetDir/$($asset.Name)"
    
    if (!(Test-Path $extractPath)) {
        Write-Host "Downloading $($asset.Name)..." -ForegroundColor Green
        Invoke-WebRequest -Uri $asset.Url -OutFile $zipPath
        
        Write-Host "Extracting $($asset.Name)..." -ForegroundColor Green
        Expand-Archive -Path $zipPath -DestinationPath $extractPath -Force
        
        Remove-Item $zipPath
    } else {
        Write-Host "Skipping $($asset.Name) (already exists)" -ForegroundColor Gray
    }
}

# Copy key models to the models folder
Write-Host "`nOrganizing models..." -ForegroundColor Yellow

$modelMappings = @(
    @{ Src = "fantasy-town/*/Models/GLB format/tree-high.glb"; Dst = "models/tree.glb" },
    @{ Src = "fantasy-town/*/Models/GLB format/rock-large.glb"; Dst = "models/rock.glb" },
    @{ Src = "fantasy-town/*/Models/GLB format/wall.glb"; Dst = "models/wall.glb" },
    @{ Src = "fantasy-town/*/Models/GLB format/roof-high.glb"; Dst = "models/roof.glb" },
    @{ Src = "mini-dungeon/*/Models/GLB format/character-human.glb"; Dst = "models/character.glb" },
    @{ Src = "mini-dungeon/*/Models/GLB format/character-orc.glb"; Dst = "models/enemy.glb" },
    @{ Src = "mini-dungeon/*/Models/GLB format/floor.glb"; Dst = "models/floor.glb" },
    @{ Src = "nature-kit/*/Models/GLTF format/tree_oak.glb"; Dst = "models/tree_oak.glb" },
    @{ Src = "nature-kit/*/Models/GLTF format/rock_largeA.glb"; Dst = "models/rock_large.glb" }
)

foreach ($mapping in $modelMappings) {
    $srcFiles = Get-ChildItem -Path $assetDir -Filter (Split-Path $mapping.Src -Leaf) -Recurse -ErrorAction SilentlyContinue
    if ($srcFiles) {
        $srcFile = $srcFiles | Select-Object -First 1
        $dstPath = "$assetDir/$($mapping.Dst)"
        Copy-Item $srcFile.FullName $dstPath -Force
        Write-Host "  Copied: $($mapping.Dst)" -ForegroundColor Green
    }
}

Write-Host "`n=== Download Complete ===" -ForegroundColor Cyan
Write-Host "Models are in: $assetDir/models/" -ForegroundColor Yellow
Write-Host "`nTo run the game:" -ForegroundColor White
Write-Host "  npx serve ." -ForegroundColor White
Write-Host "  Then open http://localhost:3000" -ForegroundColor White
