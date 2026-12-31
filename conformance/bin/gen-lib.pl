#!/usr/bin/env perl

# Make data/lib.jsonl: the results of Text::ANSI::Fold and its Util.
# usage: gen-lib.pl path/to/ANSI-Tools > data/lib.jsonl

use v5.26;
use warnings;
use utf8;
use Cwd qw(abs_path);
use File::Basename qw(dirname basename);
use File::Temp qw(tempdir);
use Unicode::UCD ();

my($here, $tools, @lib);
BEGIN {
    $here  = dirname(dirname(abs_path($0)));
    $tools = abs_path(shift(@ARGV) // die "usage: $0 path/to/ANSI-Tools\n");
    @lib   = ("$here/lib", map "$tools/$_/lib", qw(Text-ANSI-Fold Text-ANSI-Fold-Util));
}
use lib @lib;

# the tests of the modules write their records to files of their own
delete $ENV{RECORD_OUT};
require Record;
Text::ANSI::Fold->import(':constants');

my %want = ('Text::ANSI::Fold' => '2.47', 'Text::ANSI::Fold::Util' => '1.06',
	    'Text::VisualWidth::PP' => '0.09');
for (sort keys %want) {
    $_->VERSION eq $want{$_} or die "$_: version $want{$_} is required\n";
}
# 2.47 is also the version without 5bf1cc0, which makes a line of the end
# of the link.  To be removed when the version is raised.
Text::ANSI::Fold->new(width => 3, linebreak => LINEBREAK_ALL(), runin => 4,
		      text => "\e]8;;u\e\\abc:\e]8;;\e\\")->chops == 1
    or die "Text::ANSI::Fold: 5bf1cc0 is required\n";

my $json = do { no warnings q(once); $Record::json };
say $json->encode({ meta => {
    perl => sprintf('%vd', $^V), unicode => Unicode::UCD::UnicodeVersion(), modules => \%want,
} });

my $tmp = tempdir(CLEANUP => 1);
my %seen;

sub emit {
    my $file = shift;
    open my $fh, '<', $file or die "$file: $!";
    my $n = 0;
    while (<$fh>) {
	length > 4000 and next;	# long texts are for the speed tests
	my $rec = $json->decode($_);
	my $id = delete $rec->{id};
	$seen{$json->encode($rec)}++ and next;
	print;
	$n++;
    }
    $n;
}

##
## Calls in the tests of the modules
##
for my $dist (qw(Text-ANSI-Fold Text-ANSI-Fold-Util)) {
    chdir "$tools/$dist" or die "$dist: $!";
    for my $t (sort glob 't/*.t') {
	next if $t =~ /00_compile/;
	my $out = "$tmp/$dist-" . basename($t);
	local $ENV{RECORD_OUT} = $out;
	system("$^X @{[ map qq(-I$_), @lib ]} -MRecord $t > $tmp/log 2>&1") == 0
	    or die "$dist/$t failed with the recorder:\n", `tail -20 $tmp/log`;
	emit($out) if -s $out;
    }
}

##
## Random cases
##
{
    local $ENV{RECORD_OUT} = "$tmp/random";
    open my $in, '|-', $^X, map("-I$_", @lib), '-MRecord', '-' or die;
    binmode $in, ':utf8';
    print $in do { local $/; <DATA> };
    close $in or die "random cases failed\n";
    emit("$tmp/random");
}

__DATA__
use v5.26;
use warnings;
use utf8;
use Text::ANSI::Fold;
use Text::ANSI::Fold::Util;

$Record::ID = 'random';
srand 20261221;
$SIG{ALRM} = sub { print STDERR "time out\n"; exit 1 };

my @text = ('a'..'e', 0..2, ' ', ' ', ' ', qw(あ 漢 字 ー 、 。 「 」 （ ）), '(', ')',
	    'é', "e\x{301}", "か\x{309a}", '가', 'α', "\x{2764}\x{fe0f}",
	    "\x{1f468}\x{200d}\x{1f469}", "\x{1f44d}\x{1f3fd}", "_\cH_", "a\cHa", "漢\cH\cH漢");
my @seq  = ("\e[31m", "\e[1;38;5;9m", "\e[m", "\e[0m", "\e[m", "\e[39m", "\e[41m", "\e[K", "\e[2C",
	    "\e]8;;http://x\e\\", "\e]8;;\e\\");
my @ctrl = ("\t", "\n", "\r", "\r\n", "\f", "\x0b", "\0", "\x{2028}", "\e", "\e[3");

sub pick { $_[rand @_] }
sub text {
    my $max = shift;
    # some texts have no control characters or no sequences
    my @pool = (@text, @text, rand > .25 ? @seq : (), rand > .5 ? @ctrl : ());
    join '', map pick(@pool), 1 .. 1 + rand $max;
}
sub some { rand() < .25 }

# the settings, for a width (undef for a list of widths)
sub settings {
    my $width = shift;
    my %o;
    $o{boundary}  = pick(qw(word space)) if some;
    $o{linebreak} = 1 + int rand 3       if rand() < .4;
    $o{runin}     = int rand 5           if some;
    $o{runout}    = int rand 5           if some;
    $o{trim}      = 1                    if some;
    $o{padding}   = 1                    if some;
    $o{padchar}   = '_'                  if some;
    if (some) { $o{expand} = 1; $o{tabstop} = pick(2, 4, 8) if some }
    if (some) { $o{splitwide} = 1; @o{qw(lefthalf righthalf)} = ('<', '>') if rand > .5 }
    $o{ambiguous} = 'wide'               if some;
    $o{discard}   = pick([ 'EL' ], [ 'OSC' ], [ 'CONTROL' ], [ 'EL', 'OSC' ]) if some;
    if (defined $width) {
	my $room = $width;
	if ($width != 0 and some) {
	    $o{margin} = int rand 3;
	    delete $o{margin} if $width > 0 and $width <= $o{margin};
	    $room -= $o{margin} // 0;
	}
	# fold makes no progress with a prefix as wide as the width
	if (some) {
	    my @p = grep { $width < 0 or length $_ < $room } '>', '> ', '    ';
	    $o{prefix} = pick(@p) if @p;
	}
    }
    %o;
}
sub width { rand() < .05 ? -1 : 1 + int rand 20 }

sub run { my $code = shift; alarm 5; eval { $code->(); 1 }; alarm 0 }

for (1 .. 3000) {
    my $w = width;
    my $f = Text::ANSI::Fold->new(width => $w, settings($w));
    my $t = text(30);
    run sub { $f->fold($t) };
}
for (1 .. 2500) {
    my $w = width;
    my $f = Text::ANSI::Fold->new(width => $w, settings($w), text => text(40));
    run sub { $f->chops };
}
for (1 .. 500) {
    my $f = Text::ANSI::Fold->new(settings(), text => text(40));
    my @w = map { rand() < .1 ? 0 : 1 + int rand 8 } 1 .. 1 + rand 5;
    push @w, -1 if some;
    run sub { $f->chops(width => \@w) };
}
sub global {
    my %o = (ambiguous => 'narrow', expand => 0, tabstop => 8, splitwide => 0, padding => 0, @_);
    Text::ANSI::Fold->configure(%o);
}
for (1 .. 1000) {
    global(some() ? (ambiguous => 'wide') : (), some() ? (expand => 1) : (), some() ? (tabstop => 4) : ());
    my $t = text(20);
    run sub { Text::ANSI::Fold::Util::width($t) };
}
for (1 .. 500) {
    global(some() ? (padding => 1) : (), some() ? (splitwide => 1) : ());
    my @a = (text(20), int(rand 25) - 5);
    push @a, int rand 10 if rand > .2;
    push @a, text(4) if @a == 3 and some;
    run sub { Text::ANSI::Fold::Util::substr(@a) };
}
global();
for (1 .. 1500) {
    my @line = map text(8), 1 .. 2 + rand 4;
    my $t = join '', map { ($_, pick("\n", "\n", " \n", "\n  ", "\r\n", "\r", "\n\n")) } @line;
    my @o;
    push @o, interscript => '' if some;
    push @o, newline => "\r" if rand() < .1;
    run sub { Text::ANSI::Fold::ansi_unfold($t, @o) };
}

##
## Harder ones: colored and wide prefixes, those as wide as the width,
## pieces of sequences, and wide characters to fill with.  The module may
## die, or never end.
##
$Record::ID = 'hard';
srand 20261222;
$SIG{ALRM} = sub { die "time out\n" };

push @text, "\x{200d}", "\x{301}", "\x{1f1ef}\x{1f1f5}", "ｶﾞ", 'ｱ', '々', '・', '！', '…', "—",
    '“', '”', "'", '.', ',', '-', 'A', 'ㄱ', "\x{a0}", "\x{3000}", '?', '!';
push @seq, "\e[1K", "\e[38:5:1m", "\e[;m", "\e]0;t\a", "\ePq\e\\", "\e[?25l", "\e]8;id=1;http://y\a",
    "\e[", "\e]", "\e[?1m", "\x{9b}", "\x{9d}", "\x{9c}", "\x{9b}31m", "\eP", "\e[ m", "\e[1 q";
push @ctrl, "\x{2029}", "\x{85}", "\cH", "\x7f", "\a";

sub hard {
    my %o = settings(@_);
    $o{padchar} = '漢' if some;
    @o{qw(tabhead tabspace)}   = ('漢', '字') if some;
    @o{qw(lefthalf righthalf)} = ('漢', '字') if some;
    $o{prefix} = pick('> ', '漢', "\e[1m>\e[m", "\e[38;2;100;100;100m|\e[m ", "\e[31m", '0',
		      '>>>>>>', "\t", "\cH", "あ\cHあ") if rand > .5;
    %o;
}
sub run1 { my $code = shift; alarm 1; eval { $code->(); 1 }; alarm 0 }

for (1 .. 2000) {
    my $w = width;
    my $f = Text::ANSI::Fold->new(width => $w, hard($w));
    my $t = text(30);
    run1 sub { $f->fold($t) };
}
for (1 .. 2500) {
    my $w = width;
    my $f = Text::ANSI::Fold->new(width => $w, hard($w), text => text(40));
    run1 sub { $f->chops };
}
for (1 .. 500) {
    my $f = Text::ANSI::Fold->new(hard(), text => text(40));
    my @w = map { rand() < .1 ? 0 : 1 + int rand 8 } 1 .. 1 + rand 5;
    push @w, -1 if some;
    run1 sub { $f->chops(width => \@w) };
}

##
## Words: marks inside a word, no-break spaces, and letters of all scripts
##
$Record::ID = 'word';
srand 20261231;

@text = ('a'..'d', 0..3, ' ', ' ', ' ', '.', '.', ',', qw(: ' ’ · . '), ',', "\x{a0}", "\x{a0}", "\x{202f}",
    "\x{2007}", "\x{2060}", qw(é ñ α я 가 あ 漢 。 「 」 « » ! € — - _ \/), "e\x{301}", '(', ')',
    qw(س ل א ״ न म ् த ი ա ՞ ส ว ั ្ ក), "\x{200c}", "\x{200d}", "\x{301}", 'ｱ', "a\cHa", "_\cH.", ".\cH.");
@seq  = ("\e[31m", "\e[m", "\e[m", "\e[K", "\e[2C", "\e]8;;http://x\e\\", "\e]8;;\e\\");
@ctrl = ("\t", "\n", "\f", "\r");

sub word {
    my %o = settings(@_);
    $o{boundary} = 'word' if rand() < .95;
    if (rand() < .7) { $o{linebreak} = 3; @o{qw(runin runout)} = (4, 4) }
    %o;
}
sub words { rand() < .5 ? text(30) : join '', map pick(@text), 1 .. 1 + rand 40 }

for (1 .. 2500) {
    my $w = width;
    my $f = Text::ANSI::Fold->new(width => $w, word($w));
    my $t = words;
    run1 sub { $f->fold($t) };
}
for (1 .. 2500) {
    my $w = width;
    my $f = Text::ANSI::Fold->new(width => $w, word($w), text => words);
    run1 sub { $f->chops };
}

##
## Links which end after the characters taken by run-in
##
$Record::ID = 'link';
srand 20261232;

@text = (qw(a b c 1 . : ; 。 、 」 「 漢 字 é —), ',', ')', '(', ' ', ' ');
@seq  = ("\e]8;;http://x\e\\", ("\e]8;;\e\\") x 2, "\e]8;;\a", "\e]8;id=1;\e\\",
	 "\e]8;id=1;http://y\a", "\e[3m", "\e[m", "\e[m", "\e[31m", "\e[K", "\e]0;t\a");
@ctrl = ();

for (1 .. 2500) {
    my $t = join '', (map { pick(rand() < .4 ? @seq : @text) } 1 .. 3 + rand 14),
		     map pick(@seq), 1 .. rand 4;
    my $w = 1 + int rand 9;
    my $f = Text::ANSI::Fold->new(width => $w, settings($w), linebreak => pick(1, 3),
				  runin => 1 + int rand 4, runout => int rand 4, text => $t);
    run1 sub { $f->chops };
}
