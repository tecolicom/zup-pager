#!/usr/bin/env perl

# Make grammars/ from tm-grammars: the grammars in the list below, with
# the source, the license and the hash of each in SOURCES.tsv, and the
# texts of the licenses in LICENSES.txt.  The changes of our own are in
# patches/NAME.patch, and the hash is of the changed one.  It stops at a grammar whose
# license is not a permissive one which is known here.
#
# usage: ./update-grammars.pl [DIRECTORY of textmate-grammars-themes]
#
# Without a directory, the archive of $COMMIT is taken from GitHub.

use v5.24;
use warnings;
use Cwd qw(abs_path);
use Digest::SHA qw(sha256_hex);
use File::Basename qw(dirname);
use File::Temp qw(tempdir);

my $REPO   = 'shikijs/textmate-grammars-themes';
my $COMMIT = '8f1828ebccc57930cf0adde9b35ae929584fe191';

# the languages, and then the grammars which they include
my @GRAMMARS = qw(
    awk bat c clojure cmake common-lisp cpp csharp css dart diff docker
    elixir emacs-lisp erb erlang fish fsharp go graphql groovy haskell
    html ini java javascript json jsonc jsx julia kotlin latex less lua
    make markdown matlab nim nix objective-c ocaml pascal perl php
    powershell prolog proto python r raku rst ruby rust sass scala scheme
    scss shellscript sql swift toml tsx typescript typst verilog vhdl
    viml vue xml xsl yaml zig

    abap bibtex coffee cpp-macro git-commit git-rebase haml handlebars
    html-derivative json5 jsonl log pug regexp stylus system-verilog tex
    twig vb vue-directives vue-interpolations
    vue-sfc-style-variable-injection
);

my %ALLOWED = map { $_ => 1 }
    qw(MIT Apache-2.0 BSD-2-Clause BSD-3-Clause ISC TextMate);

# what NOTICE tells as NOASSERTION, by the text of the license there
my %ASSERTED = (
    elixir => 'Apache-2.0',
    nim    => 'MIT',
    sass   => 'MIT',
);

# the license in the README of a bundle of TextMate
my $TEXTMATE = <<'END';
If not otherwise specified (see below), files in this repository fall
under the following license:

    Permission to copy, use, modify, sell and distribute this
    software is granted. This software is provided "as is" without
    express or implied warranty, and with no claim as to its
    suitability for any purpose.
END

# what is not in NOTICE: the license, and where it is written
my %MISSING = (
    abap   => [ 'TextMate', 'https://github.com/pvl/abap.tmbundle/blob/master/README.md' ],
    erb    => [ 'TextMate', 'https://github.com/textmate/ruby.tmbundle/blob/master/README.mdown' ],
    toml   => [ 'TextMate', 'https://github.com/textmate/toml.tmbundle/blob/master/README.mdown' ],
    yaml   => [ 'TextMate', 'https://github.com/textmate/yaml.tmbundle/blob/master/README.mdown' ],
    matlab => [ 'BSD-2-Clause', 'https://raw.githubusercontent.com/mathworks/MATLAB-Language-grammar/master/license.txt' ],
);

sub get {
    my $url = shift;
    open my $fh, '-|', qw(curl -sSfL), $url or die "curl: $!\n";
    binmode $fh;
    local $/;
    my $data = <$fh>;
    close $fh or die "$url: not found\n";
    $data;
}

sub slurp {
    my $file = shift;
    open my $fh, '<:raw', $file or die "$file: $!\n";
    local $/;
    <$fh>;
}

sub spew {
    my($file, $data) = @_;
    open my $fh, '>:raw', $file or die "$file: $!\n";
    print $fh $data;
    close $fh or die "$file: $!\n";
}

my $out = dirname(abs_path($0)) . '/grammars';
my $top = shift // do {
    my $dir = tempdir(CLEANUP => 1);
    spew("$dir/archive.tar.gz", get("https://codeload.github.com/$REPO/tar.gz/$COMMIT"));
    system('tar', '-xzf', "$dir/archive.tar.gz", '-C', $dir, '--strip-components=1') == 0
	or die "tar: failed\n";
    $dir;
};
my $package = "$top/packages/tm-grammars";

# NOTICE: the files, the URL and the name of a license, and its text
my(%license, %block);
for (split /^={50,}\n(?=Files?:)/m, slurp("$package/NOTICE")) {
    my($files, $url, $spdx, $text) =
	/\AFiles?:\s+(.*?)\nLicense:\s*(.*?)\nSPDX:\s*(.*?)\n-{50,}\n(.*)\z/s or next;
    $text =~ s/^={50,}\s*\z//m;
    for my $name ($files =~ /([^\s,]+)\.json/g) {
	$license{$name} = $spdx eq 'NOASSERTION' ? $ASSERTED{$name} : $spdx;
	$block{$name} = [ $url, $text ];
    }
}
for my $name (keys %MISSING) {
    die "$name: now in NOTICE\n" if $license{$name};
    my($spdx, $url) = $MISSING{$name}->@*;
    $license{$name} = $spdx;
    $block{$name} = [ $url, $spdx eq 'TextMate' ? $TEXTMATE : get($url) ];
}

my %source;
{
    my $name;
    for (split /\n/, slurp("$top/sources-grammars.ts")) {
	$name = $1 if /^\s+name: '([^']+)'/;
	$source{$name} //= $1 if /^\s+source: '([^']+)'/;
    }
}

my @bad = grep { not $ALLOWED{$license{$_} // ''} } @GRAMMARS;
die map { sprintf "%s: license %s\n", $_, $license{$_} // 'unknown' } @bad if @bad;
my @lost = grep { not $source{$_} } @GRAMMARS;
die "no source: @lost\n" if @lost;

mkdir $out;
unlink glob "$out/*.json";
my @sources;
my %text;
for my $name (sort @GRAMMARS) {
    spew("$out/$name.json", slurp("$package/grammars/$name.json"));
    my $patch = dirname($out) . "/patches/$name.patch";
    if (-f $patch) {
	system('patch', '-s', "$out/$name.json", $patch) == 0
	    or die "$patch: failed\n";
    }
    my $json = slurp("$out/$name.json");
    push @sources, join "\t", $name, $license{$name}, $source{$name}, sha256_hex($json);
    my($url, $text) = $block{$name}->@*;
    $text =~ s/\r\n?/\n/g;
    $text =~ s/[ \t]+$//mg;
    $text =~ s/\A\n+|\n+\z//g;
    push $text{$text}{names}->@*, "$name ($license{$name})";
    $text{$text}{url}{$url}++;
}
spew("$out/SOURCES.tsv", join "", map "$_\n",
     "# name, license, source and SHA-256; from $REPO $COMMIT", @sources);

my $line = '=' x 72;
my $all = <<END;
The grammars for the syntax highlighting are those of the projects below,
by way of $REPO of GitHub.
END
for my $text (sort { $text{$a}{names}[0] cmp $text{$b}{names}[0] } keys %text) {
    my $names = join "\n", $text{$text}{names}->@*;
    my $urls  = join "\n", sort keys $text{$text}{url}->%*;
    $all .= "\n$line\n$names\n\n$urls\n$line\n\n$text\n";
}
spew("$out/LICENSES.txt", $all);
printf "%d grammars, %d licenses\n", 0 + @sources, 0 + keys %text;
