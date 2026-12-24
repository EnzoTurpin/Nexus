# Fenêtre d'essai des gardes du clavier et de la souris. Écrit son état dans $StateFile, et se ferme seule.
param([Parameter(Mandatory)][string]$StateFile)
Add-Type -AssemblyName System.Windows.Forms
$form = New-Object Windows.Forms.Form
$form.Text = 'NEXUS essai des gardes'
$form.StartPosition = 'Manual'
$form.Location = New-Object Drawing.Point 200, 200
$form.ClientSize = New-Object Drawing.Size 400, 300
$form.TopMost = $true
$page = New-Object Windows.Forms.TextBox
$page.Multiline = $true
$page.SetBounds(10, 10, 380, 80)
$name = New-Object Windows.Forms.TextBox
$name.SetBounds(10, 100, 380, 25)
$password = New-Object Windows.Forms.TextBox
$password.UseSystemPasswordChar = $true
$password.SetBounds(10, 135, 380, 25)
$choice = New-Object Windows.Forms.ComboBox
$choice.DropDownStyle = 'DropDownList'
$choice.Items.AddRange(@('Rouge', 'Vert', 'Bleu'))
$choice.SetBounds(210, 180, 180, 25)
$next = New-Object Windows.Forms.Button
$next.Text = 'Suivant'
$next.SetBounds(10, 180, 180, 60)
$script:clicks = 0
$save = {
    $state = "$($page.Text)|$($name.Text)|$($password.Text)|$($choice.Text)|$script:clicks"
    # Un emoji arrive en deux moitiés : la première, seule, ne doit pas faire échouer l'écriture.
    [IO.File]::WriteAllText($StateFile, $state, (New-Object Text.UTF8Encoding $false, $false))
}
$page.Add_TextChanged($save)
$name.Add_TextChanged($save)
# Entrée mène au mot de passe, comme dans certains formulaires.
$name.Add_KeyDown({ if ($_.KeyCode -eq 'Return') { $password.Select() } })
$password.Add_TextChanged($save)
$choice.Add_SelectedIndexChanged($save)
$next.Add_Click({ $script:clicks++; & $save })
$form.Controls.AddRange(@($page, $name, $password, $next, $choice))
$timer = New-Object Windows.Forms.Timer
$timer.Interval = 15000
$timer.Add_Tick({ $form.Close() })
$timer.Start()
$form.Add_Shown({
    $form.WindowState = 'Minimized'
    $form.WindowState = 'Normal'
    $form.Activate()
    $page.Select()
    & $save
})
[void]$form.ShowDialog()
